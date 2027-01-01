//! The audio-devices thread and its Windows audio objects (Core Audio, through COM).
//!
//! Windows calls our callbacks on its own threads. They only post a message here; this thread
//! does the actual work, so the callbacks return immediately as Windows requires.

use std::collections::HashMap;
use std::ptr;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, DEVICE_STATE_ACTIVE, EDataFlow, ERole, IMMDeviceEnumerator,
    IMMNotificationClient, IMMNotificationClient_Impl, eCapture, eMultimedia, eRender,
};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::{PCWSTR, Result, implement};

use super::{AudioDevicesChanged, AudioDevicesState, Msg, AudioDevice, Shared, ShortcutStatus, policy_config};
use crate::audio;
use crate::settings::OnDisconnect;
use crate::shell::tray;

pub fn run(app: AppHandle, tx: Sender<Msg>, rx: Receiver<Msg>) {
    audio::with_com("audio-devices", || serve(&app, &tx, &rx));
    tray::set_mics_muted(&app, false);
}

fn serve(app: &AppHandle, tx: &Sender<Msg>, rx: &Receiver<Msg>) -> Result<()> {
    let enumerator = audio::enumerator()?;
    let device_events: IMMNotificationClient = Notify(tx.clone()).into();
    unsafe { enumerator.RegisterEndpointNotificationCallback(&device_events)? };
    let mut mics = Mics { list: HashMap::new(), follow: false, tx: tx.clone() };
    let mut shortcut: Option<ShortcutStatus> = None;
    publish(app, &enumerator, &mut mics, &shortcut);
    let mut on_disconnect = OnDisconnect::Nothing;
    // What was paused, when, and the output that went away: back within moments, it was only a dropout.
    let mut paused: Option<(String, Instant, Vec<Session>)> = None;
    let mut default = default_output(&enumerator);

    // Sleeps until a message arrives. Bursts (one default change sends one per role) are handled together.
    'serve: while let Ok(first) = rx.recv() {
        let mut refresh = false;
        for msg in std::iter::once(first).chain(rx.try_iter()) {
            match msg {
                Msg::Stop => break 'serve,
                Msg::Refresh => refresh = true,
                // Windows then reports the change, which refreshes.
                Msg::SetDefault(id) => report(policy_config::set_default(&id)),
                Msg::MuteMics(muted) => report(mics.set_muted(muted)),
                Msg::ToggleMics => {
                    let muted = mics.all_muted().unwrap_or(false);
                    report(mics.set_muted(!muted));
                }
                Msg::OnDisconnect(choice) => on_disconnect = choice,
                Msg::Shortcut(status) => {
                    shortcut = Some(status);
                    refresh = true;
                }
            }
        }
        if refresh {
            publish(app, &enumerator, &mut mics, &shortcut);
            let now = default_output(&enumerator);
            if let (Some((old, _)), Some((new, ids))) = (&default, &now) {
                // The output in use is gone and Windows picked another (not you choosing one).
                if !ids.contains(old) {
                    match on_disconnect {
                        OnDisconnect::Nothing => {}
                        OnDisconnect::Quiet => report(lower_volume(&enumerator)),
                        OnDisconnect::Pause => match pause_all() {
                            Ok(sessions) => paused = Some((old.clone(), Instant::now(), sessions)),
                            Err(e) => report(Err(e)),
                        },
                    }
                } else if let Some((_, at, sessions)) = paused.take_if(|(gone, ..)| gone == new)
                    && at.elapsed() < DROPOUT
                {
                    for s in sessions {
                        report(s.TryPlayAsync().and_then(|p| p.join()).map(drop));
                    }
                }
            }
            default = now;
        }
    }

    drop(mics); // unregisters from every microphone
    unsafe { enumerator.UnregisterEndpointNotificationCallback(&device_events)? };
    Ok(())
}

/// How loud the output you fall back to may be right after the other one disconnects (a fraction of full).
const QUIET: f32 = 0.30;

/// Headphones back this soon only dropped out: what was paused plays on.
const DROPOUT: Duration = Duration::from_secs(10);

/// Pauses every app that's playing (those Windows' own media controls know), and returns them.
fn pause_all() -> Result<Vec<Session>> {
    let sessions = SessionManager::RequestAsync()?.join()?.GetSessions()?;
    let playing = |s: &Session| s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).is_ok_and(|p| p == Status::Playing);
    let pause = |s: &Session| s.TryPauseAsync().and_then(|p| p.join()).unwrap_or(false);
    Ok(sessions.into_iter().filter(|s| playing(s) && pause(s)).collect())
}

/// The default output's id and the ids of every active output. None when there's no output at all.
fn default_output(enumerator: &IMMDeviceEnumerator) -> Option<(String, Vec<String>)> {
    let outputs = devices(enumerator, eRender).ok()?;
    let id = outputs.iter().find(|d| d.is_default)?.id.clone();
    Some((id, outputs.into_iter().map(|d| d.id).collect()))
}

/// Lowers the default output's volume to QUIET if it's louder.
fn lower_volume(enumerator: &IMMDeviceEnumerator) -> Result<()> {
    let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)? };
    let endpoint: IAudioEndpointVolume = unsafe { device.Activate(CLSCTX_ALL, None)? };
    if unsafe { endpoint.GetMasterVolumeLevelScalar()? } > QUIET {
        unsafe { endpoint.SetMasterVolumeLevelScalar(QUIET, ptr::null())? };
    }
    Ok(())
}

fn report(result: Result<()>) {
    if let Err(e) = result {
        eprintln!("audio-devices: {e}");
    }
}

/// Re-reads the devices and tells the UI, if anything changed.
fn publish(app: &AppHandle, enumerator: &IMMDeviceEnumerator, mics: &mut Mics, shortcut: &Option<ShortcutStatus>) {
    let (outputs, inputs) = match (devices(enumerator, eRender), devices(enumerator, eCapture)) {
        (Ok(outputs), Ok(inputs)) => (outputs, inputs),
        (Err(e), _) | (_, Err(e)) => return eprintln!("audio-devices: couldn't list devices: {e}"),
    };
    if let Err(e) = mics.refresh(enumerator) {
        eprintln!("audio-devices: couldn't list microphones: {e}");
    }
    let state = AudioDevicesState { outputs, inputs, mics_muted: mics.all_muted(), shortcut: shortcut.clone() };
    let shared = app.state::<Shared>();
    let mut current = shared.state.lock().unwrap();
    if *current != state {
        tray::set_mics_muted(app, state.mics_muted == Some(true));
        *current = state.clone();
        let _ = AudioDevicesChanged(state).emit(app);
    }
}

/// Every plugged-in, enabled output (`eRender`) or microphone (`eCapture`), by name.
fn devices(enumerator: &IMMDeviceEnumerator, flow: EDataFlow) -> Result<Vec<AudioDevice>> {
    // No default when there's no such device at all.
    let default = unsafe { enumerator.GetDefaultAudioEndpoint(flow, eMultimedia) }.and_then(|d| audio::device_id(&d)).ok();
    let list = unsafe { enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)? };
    let mut devices = Vec::new();
    for i in 0..unsafe { list.GetCount()? } {
        let device = unsafe { list.Item(i)? };
        let id = audio::device_id(&device)?;
        let name = audio::friendly_name(&device).unwrap_or_else(|_| "Unknown device".into());
        devices.push(AudioDevice { is_default: default.as_ref() == Some(&id), id, name });
    }
    devices.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(devices)
}

/// Every plugged-in, enabled microphone, with a callback on its mute switch.
struct Mics {
    list: HashMap<String, Mic>,
    /// Whether all were muted when last checked. Newly plugged-in microphones follow it.
    follow: bool,
    tx: Sender<Msg>,
}

struct Mic {
    endpoint: IAudioEndpointVolume,
    events: IAudioEndpointVolumeCallback,
}

impl Mics {
    fn refresh(&mut self, enumerator: &IMMDeviceEnumerator) -> Result<()> {
        let list = unsafe { enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)? };
        let mut seen = Vec::new();
        for i in 0..unsafe { list.GetCount()? } {
            let device = unsafe { list.Item(i)? };
            let id = audio::device_id(&device)?;
            if !self.list.contains_key(&id) {
                let endpoint: IAudioEndpointVolume = unsafe { device.Activate(CLSCTX_ALL, None)? };
                let events: IAudioEndpointVolumeCallback = Notify(self.tx.clone()).into();
                unsafe { endpoint.RegisterControlChangeNotify(&events)? };
                if self.follow {
                    // Only logged: this microphone is still tracked and the rest still get their turn.
                    report(unsafe { endpoint.SetMute(true, ptr::null()) });
                }
                self.list.insert(id.clone(), Mic { endpoint, events });
            }
            seen.push(id);
        }
        self.list.retain(|id, _| seen.contains(id)); // dropping one unregisters it
        Ok(())
    }

    /// None when there are no microphones.
    fn all_muted(&mut self) -> Option<bool> {
        if self.list.is_empty() {
            return None;
        }
        let muted = self.list.values().all(|m| unsafe { m.endpoint.GetMute() }.is_ok_and(|b| b.as_bool()));
        self.follow = muted;
        Some(muted)
    }

    /// Windows then reports each change, which refreshes. Tries every microphone, even after one fails (one
    /// just disconnecting, say), then returns the first failure.
    fn set_muted(&self, muted: bool) -> Result<()> {
        self.list.values().map(|m| unsafe { m.endpoint.SetMute(muted, ptr::null()) }).fold(Ok(()), Result::and)
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        let _ = unsafe { self.endpoint.UnregisterControlChangeNotify(&self.events) };
    }
}

// ---- Callbacks: each one just posts `Refresh` to the worker thread. ---------------------------

/// Devices plugged in, removed, enabled, disabled or made the default, and a microphone (un)muted.
#[implement(IMMNotificationClient, IAudioEndpointVolumeCallback)]
struct Notify(Sender<Msg>);

impl Notify_Impl {
    fn refresh(&self) -> Result<()> {
        let _ = self.0.send(Msg::Refresh);
        Ok(())
    }
}

impl IMMNotificationClient_Impl for Notify_Impl {
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        self.refresh()
    }
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.refresh()
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.refresh()
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        self.refresh()
    }
    // Fires often (levels, formats); names rarely change, so it's ignored.
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

impl IAudioEndpointVolumeCallback_Impl for Notify_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        self.refresh()
    }
}
