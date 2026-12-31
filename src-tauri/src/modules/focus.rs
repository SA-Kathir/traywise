//! Focus: a Pomodoro-style timer (focus and rest rounds) that switches Windows' Do not disturb, plus the
//! plain Do not disturb switch.
//!
//! Windows has no public API for this. Its own switch is the older Focus assist ("quiet hours")
//! setting underneath, so this module uses the two undocumented pieces Windows itself uses:
//! - reading and watching: the WNF state Windows announces each change on (no polling; one
//!   callback per change, from wherever it was changed);
//! - switching: the `IQuietHoursSettings` COM object, set to "priority only" (on) or "unrestricted"
//!   (off), the same two values Windows' own switch writes.
//!
//! Tested on Windows 11 26200. If either piece is missing on some other build, the tile says it's
//! unavailable rather than guessing. One thread, which sleeps until a change or a timer runs out.

#![allow(non_snake_case)] // method names must match Windows' interface

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, PCWSTR, PWSTR, interface};

use crate::module::{Module, ModuleId};
use crate::settings::SettingsState;
use crate::shell::tray;

/// WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED: 0 when Do not disturb is off, 1 (priority only) or
/// 2 (alarms only) when it's on.
const QUIET_HOURS: u64 = 0x0D83_063E_A3BF_1C75;
const QUIET_HOURS_SETTINGS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
const OFF: &str = "Microsoft.QuietHoursProfile.Unrestricted";
const ON: &str = "Microsoft.QuietHoursProfile.PriorityOnly";

// Only the first two methods are used, and they come first.
#[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuietHoursSettings: IUnknown {
    fn get_UserSelectedProfile(&self, id: *mut PWSTR) -> HRESULT;
    fn put_UserSelectedProfile(&self, id: PCWSTR) -> HRESULT;
}

type WnfCallback = unsafe extern "system" fn(u64, u32, *const c_void, *const c_void, *const c_void, u32) -> i32;

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryWnfStateData(
        name: *const u64,
        type_id: *const c_void,
        scope: *const c_void,
        stamp: *mut u32,
        buffer: *mut c_void,
        size: *mut u32,
    ) -> i32;
    fn RtlSubscribeWnfStateChangeNotification(
        subscription: *mut *mut c_void,
        name: u64,
        stamp: u32,
        callback: WnfCallback,
        context: *const c_void,
        type_id: *const c_void,
        group: u32,
        unknown: u32,
    ) -> i32;
    fn RtlUnsubscribeWnfStateChangeNotification(subscription: *mut c_void) -> i32;
}

/// The plain Do not disturb switch (its own tile).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum FocusMode {
    Off,
    On,
}

/// Which part of the cycle is running.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Focus,
    Rest,
    /// The longer rest after the last round.
    LongRest,
}

/// What the tile's buttons do to the running cycle.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum FocusAction {
    Pause,
    Resume,
    /// Jump to the next phase now.
    Skip,
    /// Stop the cycle.
    End,
}

/// Everything the tiles show.
#[derive(Clone, Debug, Default, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FocusState {
    /// Do not disturb is on, however it was switched on.
    pub on: bool,
    /// False if this Windows doesn't have what it needs; the tiles say so.
    pub available: bool,
    /// The running cycle's phase, or None when no cycle is running.
    pub phase: Option<Phase>,
    /// Which round (1 to 4) the cycle is in.
    pub round: Option<u8>,
    /// How long the current phase is, in minutes.
    pub minutes: Option<u32>,
    /// While it runs: when the phase ends, in milliseconds since 1970 (like `Date.now()`).
    pub ends_at: Option<f64>,
    /// While paused (or waiting for a tap to start the phase): the time left, in milliseconds.
    pub left_ms: Option<f64>,
}

/// Sent to the UI whenever the state changes.
#[derive(Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct FocusChanged(pub FocusState);

enum Msg {
    Set(FocusMode),
    Start { focus: u32, rest: u32 },
    Control(FocusAction),
    /// Windows says Do not disturb changed (here or anywhere else), or the PC woke up. A cycle carries on
    /// regardless; its next wait is worked out anew, so a phase that ran out during sleep ends at once.
    Changed,
    /// The phase ran out by itself.
    Ended,
    /// Traywise is about to exit: end a cycle's hold on Do not disturb, then answer.
    Leaving(Sender<()>),
    /// It didn't exit after all (the installer couldn't start), so the cycle carries on.
    Stayed,
    Stop,
}

/// The longest focus or rest, in minutes (8 hours).
const MAX_MINUTES: u32 = 480;
/// How long exiting waits for Do not disturb. A stuck Windows call mustn't keep Traywise open.
const LEAVE_WAIT: Duration = Duration::from_secs(1);
/// How long Windows may take to announce a switch the cycle made.
const SETTLE: Duration = Duration::from_secs(2);
/// Focus rounds before the long rest.
const ROUNDS: u8 = 4;

/// A running or paused cycle: focus and rest rounds, then one long rest. Kept apart from the Windows
/// calls so it can be tested.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cycle {
    focus: u32,
    rest: u32,
    long_rest: u32,
    phase: Phase,
    round: u8,
    /// When the phase ends, while it runs.
    ends: Instant,
    /// Time left, while paused.
    paused: Option<Duration>,
}

impl Cycle {
    fn start(focus: u32, rest: u32, long_rest: u32, now: Instant) -> Self {
        let clamp = |m: u32| m.clamp(1, MAX_MINUTES);
        let mut cycle = Self { focus: clamp(focus), rest: clamp(rest), long_rest: clamp(long_rest), phase: Phase::Focus, round: 1, ends: now, paused: None };
        cycle.ends = now + cycle.length();
        cycle
    }

    fn minutes(&self) -> u32 {
        match self.phase {
            Phase::Focus => self.focus,
            Phase::Rest => self.rest,
            Phase::LongRest => self.long_rest,
        }
    }

    fn length(&self) -> Duration {
        Duration::from_secs(u64::from(self.minutes()) * 60)
    }

    fn remaining(&self, now: Instant) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(now))
    }

    fn pause(&mut self, now: Instant) {
        if self.paused.is_none() {
            self.paused = Some(self.remaining(now));
        }
    }

    fn resume(&mut self, now: Instant) {
        if let Some(left) = self.paused.take() {
            self.ends = now + left;
        }
    }

    /// The cycle after this phase: None once the long rest is over. With `auto` the next phase starts
    /// at once; otherwise it waits, paused at its full length, for a tap.
    fn advance(self, now: Instant, auto: bool) -> Option<Self> {
        let (phase, round) = match self.phase {
            Phase::Focus if self.round >= ROUNDS => (Phase::LongRest, self.round),
            Phase::Focus => (Phase::Rest, self.round),
            Phase::Rest => (Phase::Focus, self.round + 1),
            Phase::LongRest => return None,
        };
        let mut next = Self { phase, round, ends: now, paused: None, ..self };
        next.ends = now + next.length();
        if !auto {
            next.paused = Some(next.length());
        }
        Some(next)
    }
}

/// Whether the cycle wants Do not disturb on in a phase (`None` once it has ended), from the two settings.
fn wants_dnd(phase: Option<Phase>, while_focusing: bool, during_rest: bool) -> bool {
    match phase {
        Some(Phase::Focus) => while_focusing,
        Some(_) => during_rest,
        None => false,
    }
}

/// What to set Do not disturb to now, if anything. `held` is what it was before the cycle switched it on,
/// while the cycle has it on: whatever that was comes back, so yours is never lost or left on.
fn hold<T>(held: &mut Option<T>, wanted: bool, on: T, now: impl FnOnce() -> T) -> Option<T> {
    match (wanted, held.is_some()) {
        (true, false) => {
            *held = Some(now());
            Some(on)
        }
        (false, true) => held.take(),
        _ => None,
    }
}

#[derive(Default)]
pub struct Shared {
    /// Only set while the module is running.
    tx: Mutex<Option<Sender<Msg>>>,
    state: Mutex<FocusState>,
}

pub struct Focus {
    app: AppHandle,
    worker: Option<JoinHandle<()>>,
}

impl Focus {
    pub fn new(app: AppHandle) -> Self {
        app.manage(Shared::default());
        Self { app, worker: None }
    }
}

impl Module for Focus {
    fn id(&self) -> ModuleId {
        ModuleId::Focus
    }

    fn start(&mut self) -> Result<(), String> {
        let (tx, rx) = channel();
        *self.app.state::<Shared>().tx.lock().unwrap() = Some(tx.clone());
        let app = self.app.clone();
        let worker = std::thread::Builder::new()
            .name("focus".into())
            .spawn(move || {
                crate::audio::with_com("focus", || {
                    run(app, tx, rx);
                    Ok(())
                })
            })
            .map_err(|e| e.to_string())?;
        self.worker = Some(worker);
        Ok(())
    }

    /// Leaves Do not disturb as it is: switching the module off isn't asking for notifications back.
    fn stop(&mut self) {
        let shared = self.app.state::<Shared>();
        if let Some(tx) = shared.tx.lock().unwrap().take() {
            let _ = tx.send(Msg::Stop);
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        *shared.state.lock().unwrap() = FocusState::default();
        tray::set_focus(&self.app, None, None);
    }
}

fn run(app: AppHandle, tx: Sender<Msg>, rx: Receiver<Msg>) {
    let settings: Option<IQuietHoursSettings> = unsafe { CoCreateInstance(&QUIET_HOURS_SETTINGS, None, CLSCTX_ALL) }
        .inspect_err(|e| eprintln!("focus: quiet hours settings unavailable: {e}"))
        .ok();
    let watch = Watch::start(tx);
    let set = |id: &HSTRING| {
        if let Some(settings) = &settings
            && let Err(e) = unsafe { settings.put_UserSelectedProfile(PCWSTR(id.as_ptr())) }.ok()
        {
            eprintln!("focus: couldn't switch Do not disturb: {e}");
        }
    };
    // What you have it set to: off, priority only or alarms only.
    let selected = || {
        let mut id = PWSTR::null();
        let read_it = settings.as_ref().is_some_and(|s| unsafe { s.get_UserSelectedProfile(&mut id) }.is_ok()) && !id.is_null();
        let id = if read_it { crate::audio::take_string(id) } else { String::new() };
        // Windows wouldn't say: go by whether it's on.
        HSTRING::from(if id.is_empty() { if read() == Some(true) { ON } else { OFF } } else { &id })
    };
    // Do not disturb follows the phase that is starting, per the two settings.
    let enter = |phase: Option<Phase>, held: &mut Option<HSTRING>| {
        let s = app.state::<SettingsState>().get();
        if let Some(id) = hold(held, wants_dnd(phase, s.focus_dnd_focus, s.focus_dnd_rest), HSTRING::from(ON), selected) {
            set(&id);
        }
    };
    let mut cycle: Option<Cycle> = None;
    // What Do not disturb was before the cycle switched it on, and when that was.
    let mut held: Option<HSTRING> = None;
    let mut held_at = Instant::now();
    loop {
        publish(&app, read(), cycle, settings.is_some() && watch.is_some());

        let msg = match cycle.filter(|c| c.paused.is_none()) {
            Some(c) => rx.recv_timeout(c.ends.saturating_duration_since(Instant::now())).unwrap_or_else(|e| match e {
                RecvTimeoutError::Timeout => Msg::Ended,
                RecvTimeoutError::Disconnected => Msg::Stop,
            }),
            None => rx.recv().unwrap_or(Msg::Stop),
        };
        let (now, was_held) = (Instant::now(), held.is_some());
        match msg {
            Msg::Set(mode) => {
                held = None; // your choice, so the cycle has nothing to put back
                set(&HSTRING::from(if mode == FocusMode::On { ON } else { OFF }));
            }
            Msg::Start { focus, rest } => {
                cycle = Some(Cycle::start(focus, rest, app.state::<SettingsState>().get().focus_long_rest, now));
                enter(Some(Phase::Focus), &mut held);
            }
            Msg::Control(action) => match (action, cycle.as_mut()) {
                (FocusAction::Pause, Some(c)) => c.pause(now),
                (FocusAction::Resume, Some(c)) => c.resume(now),
                (FocusAction::Skip | FocusAction::End, Some(_)) => {
                    let auto = app.state::<SettingsState>().get().focus_auto_next;
                    cycle = cycle.and_then(|c| if action == FocusAction::Skip { c.advance(now, auto) } else { None });
                    enter(cycle.map(|c| c.phase), &mut held);
                }
                _ => {}
            },
            Msg::Ended => {
                let s = app.state::<SettingsState>().get();
                if s.focus_chime {
                    chime();
                }
                cycle = cycle.and_then(|c| c.advance(now, s.focus_auto_next));
                enter(cycle.map(|c| c.phase), &mut held);
            }
            Msg::Leaving(done) => {
                enter(None, &mut held);
                // Before `publish`, whose tray update needs the main thread, which may be waiting right here.
                let _ = done.send(());
            }
            Msg::Stayed => {
                if cycle.is_some() {
                    enter(cycle.map(|c| c.phase), &mut held);
                }
            }
            // Switched off in Windows while the cycle had it on: yours now. (Not right after the cycle's own
            // switch, whose announcement may still be on its way.)
            Msg::Changed => {
                if held.is_some() && read() == Some(false) && held_at.elapsed() > SETTLE {
                    held = None;
                }
            }
            Msg::Stop => break,
        }
        if held.is_some() != was_held {
            held_at = Instant::now();
        }
    }
    drop(watch);
}

static CHIME: &[u8] = include_bytes!("../../assets/focus-chime.wav");

/// A soft two-note sound, played by Windows in the background (no audio library, no thread).
fn chime() {
    // The bytes are 'static, so Windows can keep reading them after this returns.
    let _ = unsafe { PlaySoundW(PCWSTR(CHIME.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

/// Whether Do not disturb is on. None if Windows doesn't have the state.
fn read() -> Option<bool> {
    let mut value = 0u32;
    let (mut stamp, mut size) = (0u32, 4u32);
    let status = unsafe {
        NtQueryWnfStateData(&QUIET_HOURS, std::ptr::null(), std::ptr::null(), &mut stamp, (&raw mut value).cast(), &mut size)
    };
    (status >= 0 && size == 4).then_some(value != 0)
}

/// Windows' announcements of Do not disturb changes, while this lives.
struct Watch {
    subscription: *mut c_void,
    /// Where the callback sends; boxed so its address stays put for Windows.
    _tx: Box<Sender<Msg>>,
}

impl Watch {
    fn start(tx: Sender<Msg>) -> Option<Self> {
        let tx = Box::new(tx);
        let mut subscription = std::ptr::null_mut();
        let status = unsafe {
            RtlSubscribeWnfStateChangeNotification(
                &mut subscription,
                QUIET_HOURS,
                0,
                changed,
                (&raw const *tx).cast(),
                std::ptr::null(),
                0,
                0,
            )
        };
        if status < 0 {
            eprintln!("focus: couldn't watch Do not disturb: {status:#x}");
            return None;
        }
        Some(Self { subscription, _tx: tx })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // Waits for a callback that's running, so `_tx` outlives every call.
        unsafe { RtlUnsubscribeWnfStateChangeNotification(self.subscription) };
    }
}

unsafe extern "system" fn changed(_: u64, _: u32, _: *const c_void, context: *const c_void, _: *const c_void, _: u32) -> i32 {
    let tx = unsafe { &*context.cast::<Sender<Msg>>() };
    let _ = tx.send(Msg::Changed);
    0
}

fn publish(app: &AppHandle, on: Option<bool>, cycle: Option<Cycle>, works: bool) {
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let ends_at = cycle.filter(|c| c.paused.is_none()).map(|c| {
        let end = SystemTime::now() + c.ends.saturating_duration_since(Instant::now());
        ms(end.duration_since(UNIX_EPOCH).unwrap_or_default())
    });
    let state = FocusState {
        on: on == Some(true),
        available: works && on.is_some(),
        phase: cycle.map(|c| c.phase),
        round: cycle.map(|c| c.round),
        minutes: cycle.map(|c| c.minutes()),
        ends_at,
        left_ms: cycle.and_then(|c| c.paused).map(ms),
    };
    let line = cycle.map(|c| match (c.paused, c.phase) {
        (Some(_), _) => "Focus paused".to_string(),
        (None, Phase::Focus) => format!("Focus until {}", super::keep_awake::clock_in(c.ends.saturating_duration_since(Instant::now()))),
        (None, _) => format!("Resting until {}", super::keep_awake::clock_in(c.ends.saturating_duration_since(Instant::now()))),
    });
    let shared = app.state::<Shared>();
    let mut current = shared.state.lock().unwrap();
    if *current != state {
        tray::set_focus(app, line, cycle.map(|c| c.paused.is_some()));
        *current = state.clone();
        let _ = FocusChanged(state).emit(app);
    }
}

/// The PC woke up: waiting doesn't count the time it slept.
pub fn woke(app: &AppHandle) {
    if let Some(shared) = app.try_state::<Shared>() {
        let _ = send(&shared, Msg::Changed);
    }
}

/// Whether a focus/rest cycle is running.
pub fn running(app: &AppHandle) -> bool {
    app.try_state::<Shared>().is_some_and(|s| s.state.lock().unwrap().phase.is_some())
}

/// Called just before Traywise exits. A running (or paused) cycle ends with it, so Do not disturb goes
/// where ending the cycle would put it. Without a cycle nothing changes.
pub fn leaving(app: &AppHandle) {
    let Some(shared) = app.try_state::<Shared>() else { return };
    let (done, wait) = channel();
    if send(&shared, Msg::Leaving(done)).is_ok() {
        let _ = wait.recv_timeout(LEAVE_WAIT);
    }
}

/// Called when Traywise didn't exit after `leaving`: puts Do not disturb back for the cycle.
pub fn stayed(app: &AppHandle) {
    let _ = send(&app.state::<Shared>(), Msg::Stayed);
}

/// The latest state. Default (off, unavailable) while the module is switched off.
#[tauri::command]
#[specta::specta]
pub fn focus_state(shared: State<Shared>) -> FocusState {
    shared.state.lock().unwrap().clone()
}

/// Do not disturb on or off, on its own (a running cycle carries on).
#[tauri::command]
#[specta::specta]
pub fn focus_set(shared: State<Shared>, mode: FocusMode) -> Result<(), String> {
    send(&shared, Msg::Set(mode))
}

/// Starts a cycle of focus and rest rounds, in minutes. Starting again restarts it.
#[tauri::command]
#[specta::specta]
pub fn focus_start(shared: State<Shared>, focus: u32, rest: u32) -> Result<(), String> {
    send(&shared, Msg::Start { focus, rest })
}

/// Pause, resume, skip to the next phase, or end the running cycle.
#[tauri::command]
#[specta::specta]
pub fn focus_control(shared: State<Shared>, action: FocusAction) -> Result<(), String> {
    send(&shared, Msg::Control(action))
}

fn send(shared: &Shared, msg: Msg) -> Result<(), String> {
    let tx = shared.tx.lock().unwrap();
    tx.as_ref().ok_or("Focus is off")?.send(msg).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn last(mut cycle: Cycle, now: Instant) -> Cycle {
        while let Some(next) = cycle.advance(now, true) {
            cycle = next;
        }
        cycle
    }

    #[test]
    fn four_rounds_then_a_long_rest() {
        use Phase::*;
        let now = Instant::now();
        let mut cycle = Cycle::start(25, 5, 15, now);
        let mut seen = vec![(cycle.phase, cycle.round)];
        while let Some(next) = cycle.advance(now, true) {
            seen.push((next.phase, next.round));
            cycle = next;
        }
        assert_eq!(seen, [(Focus, 1), (Rest, 1), (Focus, 2), (Rest, 2), (Focus, 3), (Rest, 3), (Focus, 4), (LongRest, 4)]);
    }

    #[test]
    fn each_phase_has_its_own_length() {
        let now = Instant::now();
        let c = Cycle::start(25, 5, 15, now);
        assert_eq!(c.ends, now + Duration::from_secs(25 * 60));
        assert_eq!(c.advance(now, true).unwrap().ends, now + Duration::from_secs(5 * 60));
        let long = last(c, now);
        assert_eq!((long.phase, long.minutes()), (Phase::LongRest, 15));
        let clamped = Cycle::start(0, 9999, 1, now);
        assert_eq!((clamped.focus, clamped.rest), (1, 480), "lengths are clamped");
    }

    #[test]
    fn without_auto_start_the_next_phase_waits() {
        let now = Instant::now();
        let mut next = Cycle::start(25, 5, 15, now).advance(now, false).unwrap();
        assert_eq!((next.phase, next.paused), (Phase::Rest, Some(Duration::from_secs(5 * 60))));
        let later = now + Duration::from_secs(60);
        next.resume(later);
        assert_eq!((next.paused, next.ends), (None, later + Duration::from_secs(5 * 60)));
    }

    #[test]
    fn pausing_keeps_the_time_left() {
        let now = Instant::now();
        let mut c = Cycle::start(25, 5, 15, now);
        c.pause(now + Duration::from_secs(10 * 60));
        assert_eq!(c.remaining(now + Duration::from_secs(99 * 60)), Duration::from_secs(15 * 60));
        c.resume(now + Duration::from_secs(20 * 60));
        assert_eq!(c.remaining(now + Duration::from_secs(21 * 60)), Duration::from_secs(14 * 60));
    }

    /// Do not disturb after each phase of `phases`, starting from `dnd`; `each` runs after a phase has started.
    fn dnd_through(phases: &[Option<Phase>], mut dnd: &'static str, (mut focus, rest): (bool, bool), each: impl Fn(usize, &mut bool)) -> Vec<&'static str> {
        let mut held = None;
        let mut seen = Vec::new();
        for (i, phase) in phases.iter().enumerate() {
            if let Some(set) = hold(&mut held, wants_dnd(*phase, focus, rest), "on", || dnd) {
                dnd = set;
            }
            seen.push(dnd);
            each(i, &mut focus);
        }
        seen
    }

    #[test]
    fn do_not_disturb_follows_the_phase_and_comes_back() {
        use Phase::*;
        let cycle = [Some(Focus), Some(Rest), Some(Focus), Some(LongRest), None];
        let run = |dnd, settings| dnd_through(&cycle, dnd, settings, |_, _| ());
        assert_eq!(run("off", (true, false)), ["on", "off", "on", "off", "off"]);
        assert_eq!(run("off", (true, true)), ["on", "on", "on", "on", "off"], "kept on through rests");
        assert_eq!(run("off", (false, true)), ["off", "on", "off", "on", "off"], "only during rests");
        assert_eq!(run("off", (false, false)), ["off"; 5], "never touched");
        assert_eq!(run("on", (true, false)), ["on"; 5], "yours: never switched off");
        assert_eq!(run("alarms", (true, false)), ["on", "alarms", "on", "alarms", "alarms"], "alarms only comes back");
        let switched = dnd_through(&cycle, "off", (true, false), |i, focus| *focus &= i != 0);
        assert_eq!(switched, ["on", "off", "off", "off", "off"], "the setting switched off during round 1");
    }
}
