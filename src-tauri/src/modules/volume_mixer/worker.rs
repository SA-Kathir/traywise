//! The mixer's background thread and its Windows audio objects (Core Audio, through COM).
//!
//! Windows calls our callbacks on its own threads. They only post a message here; this thread
//! does the actual work, so the callbacks return immediately as Windows requires.

use std::collections::HashMap;
use std::ptr;
use std::sync::mpsc::{Receiver, Sender};

use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use windows::Win32::Foundation::{PROPERTYKEY, S_OK};
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, AudioSessionDisconnectReason, AudioSessionState, AudioSessionStateExpired,
    DEVICE_STATE, DEVICE_STATE_ACTIVE, EDataFlow, ERole, IAudioSessionControl, IAudioSessionControl2, IAudioSessionEvents,
    IAudioSessionEvents_Impl, IAudioSessionManager2, IAudioSessionNotification, IAudioSessionNotification_Impl,
    IMMDevice, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl, ISimpleAudioVolume, eMultimedia, eRender,
};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::{BOOL, GUID, Interface, PCWSTR, Ref, Result, implement};

use super::app_info::{self, AppInfo};
use super::app_output::Router;
use crate::audio;
use crate::modules::audio_devices::AudioDevice;
use super::{AppAudio, Level, MixerChanged, MixerState, Msg, Shared, Target};

pub fn run(app: AppHandle, tx: Sender<Msg>, rx: Receiver<Msg>) {
    audio::with_com("volume-mixer", || serve(&app, &tx, &rx));
}

fn serve(app: &AppHandle, tx: &Sender<Msg>, rx: &Receiver<Msg>) -> Result<()> {
    let enumerator = audio::enumerator()?;
    let device_events: IMMNotificationClient = DeviceEvents(tx.clone()).into();
    unsafe { enumerator.RegisterEndpointNotificationCallback(&device_events)? };

    let router = Router::new();
    let mut names = HashMap::new();
    let mut device = Device::open(&enumerator, tx);
    publish(app, &mut device, &mut names, router.as_ref());

    let (mut visible, mut dirty) = (false, false);
    // Sleeps until a message arrives. Bursts (a slider drag, many callbacks) are handled together.
    'serve: while let Ok(first) = rx.recv() {
        let (mut refresh, mut new_device) = (false, false);
        for msg in std::iter::once(first).chain(rx.try_iter()) {
            match (msg, device.as_mut()) {
                (Msg::Stop, _) => break 'serve,
                (Msg::Refresh, _) => refresh = true,
                (Msg::Visible(v), _) => visible = v,
                (Msg::DeviceChanged, _) => new_device = true,
                (Msg::SetVolume(target, volume), Some(d)) => report(d.set_volume(target, volume)),
                (Msg::SetMute(target, muted), Some(d)) => report(d.set_mute(target, muted)),
                (Msg::SetOutput(pid, output), Some(d)) => {
                    if let Some(r) = &router {
                        report(r.set(pid, output.as_deref()));
                        d.routes.remove(&pid);
                        refresh = true;
                    }
                }
                (Msg::ResetOutputs, Some(d)) => {
                    if let Some(r) = &router {
                        report(r.reset_all());
                        d.routes.clear();
                        refresh = true;
                    }
                }
                (_, None) => {} // no output device: nothing to change
            }
        }
        if new_device {
            drop(device.take()); // unregisters from the old devices first
            device = Device::open(&enumerator, tx);
        }
        dirty |= refresh;
        // A device change is read even while hidden: it clears apps' routes to an unplugged device.
        if (visible && dirty) || new_device {
            dirty = false;
            publish(app, &mut device, &mut names, router.as_ref());
        }
    }

    drop(device);
    unsafe { enumerator.UnregisterEndpointNotificationCallback(&device_events)? };
    Ok(())
}

fn report(result: Result<()>) {
    if let Err(e) = result {
        eprintln!("volume-mixer: {e}");
    }
}

/// Windows' 0.0–1.0 scale to whole percent.
fn percent(scalar: f32) -> u8 {
    (scalar.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// Re-reads everything and tells the UI, if anything changed.
fn publish(app: &AppHandle, device: &mut Option<Device>, names: &mut HashMap<u32, AppInfo>, router: Option<&Router>) {
    let state = match device.as_mut().map(|d| d.snapshot(names, router)) {
        Some(Ok(state)) => state,
        Some(Err(e)) => {
            eprintln!("volume-mixer: couldn't read the mixer: {e}");
            return;
        }
        None => MixerState::default(),
    };
    let shared = app.state::<Shared>();
    let mut current = shared.state.lock().unwrap();
    if *current != state {
        *current = state.clone();
        let _ = MixerChanged(state).emit(app);
    }
}

/// The default output device's volume, and every output's sessions (an app set to another device
/// plays there), with our callbacks registered on them.
struct Device {
    name: Option<String>,
    endpoint: IAudioEndpointVolume,
    endpoint_events: IAudioEndpointVolumeCallback,
    /// One per plugged-in output, with its new-session callback.
    managers: Vec<(IAudioSessionManager2, IAudioSessionNotification)>,
    outputs: Vec<AudioDevice>,
    /// Every session we're listening to, by its instance id (unique across devices).
    sessions: HashMap<String, Session>,
    /// The device each app is set to, by process id. Re-read when its sessions change.
    routes: HashMap<u32, Option<String>>,
    tx: Sender<Msg>,
}

struct Session {
    control: IAudioSessionControl,
    events: IAudioSessionEvents,
    pid: u32,
    volume: ISimpleAudioVolume,
}

impl Device {
    /// None when there's no output device (or it can't be opened); a device change retries.
    fn open(enumerator: &IMMDeviceEnumerator, tx: &Sender<Msg>) -> Option<Self> {
        let open = || -> Result<Self> {
            unsafe {
                let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
                let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
                let endpoint_events: IAudioEndpointVolumeCallback = Notify(tx.clone()).into();
                endpoint.RegisterControlChangeNotify(&endpoint_events)?;
                let default = audio::device_id(&device)?;
                let name = audio::friendly_name(&device).ok();
                let mut this = Self {
                    name,
                    endpoint,
                    endpoint_events,
                    managers: Vec::new(),
                    outputs: Vec::new(),
                    sessions: HashMap::new(),
                    routes: HashMap::new(),
                    tx: tx.clone(),
                };
                // Filled in place, so an error part-way still unregisters what was registered.
                let list = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
                for i in 0..list.GetCount()? {
                    // One that won't open (just unplugged, say) mustn't cost the others.
                    report(this.add_output(&list.Item(i)?, &default));
                }
                this.outputs.sort_by(|a, b| a.name.cmp(&b.name));
                Ok(this)
            }
        };
        open().map_err(|e| eprintln!("volume-mixer: no output device ({e})")).ok()
    }

    /// Listens to one output's apps, and lists it.
    fn add_output(&mut self, output: &IMMDevice, default: &str) -> Result<()> {
        let id = audio::device_id(output)?;
        let manager: IAudioSessionManager2 = unsafe { output.Activate(CLSCTX_ALL, None)? };
        let session_created: IAudioSessionNotification = Notify(self.tx.clone()).into();
        unsafe { manager.RegisterSessionNotification(&session_created)? };
        self.managers.push((manager, session_created));
        let name = audio::friendly_name(output).unwrap_or_else(|_| "Unknown device".into());
        self.outputs.push(AudioDevice { is_default: id == default, id, name });
        Ok(())
    }

    fn snapshot(&mut self, names: &mut HashMap<u32, AppInfo>, router: Option<&Router>) -> Result<MixerState> {
        let master = unsafe {
            Level {
                volume: percent(self.endpoint.GetMasterVolumeLevelScalar()?),
                muted: self.endpoint.GetMute()?.as_bool(),
            }
        };
        let mut controls = Vec::new();
        for (manager, _) in &self.managers {
            // Also required before Windows sends new-session notifications at all.
            let list = unsafe { manager.GetSessionEnumerator()? };
            for i in 0..unsafe { list.GetCount()? } {
                controls.push(unsafe { list.GetSession(i)? });
            }
        }
        let mut apps: Vec<AppAudio> = Vec::new();
        let mut seen = Vec::new();
        for control in controls {
            let control2: IAudioSessionControl2 = control.cast()?;
            let id = audio::take_string(unsafe { control2.GetSessionInstanceIdentifier()? });
            seen.push(id.clone());
            if !self.sessions.contains_key(&id) {
                let events: IAudioSessionEvents = Notify(self.tx.clone()).into();
                unsafe { control.RegisterAudioSessionNotification(&events)? };
                let pid = unsafe { control2.GetProcessId()? };
                let volume = control.cast()?;
                self.sessions.insert(id.clone(), Session { control: control.clone(), events, pid, volume });
                // A new session can mean the app was sent to another device.
                self.routes.remove(&pid);
                // It can also be another app that was given a closed one's process id.
                names.remove(&pid);
            }
            if unsafe { control.GetState()? } == AudioSessionStateExpired {
                continue;
            }
            let pid = self.sessions[&id].pid;
            // An app can have several sessions; the first one stands for the app.
            if apps.iter().any(|a| a.pid == pid) {
                continue;
            }
            let system_sounds = unsafe { control2.IsSystemSoundsSession() } == S_OK;
            let output = match router {
                Some(r) if !system_sounds => self.route(r, pid),
                _ => None,
            };
            let session = &self.sessions[&id];
            let info = names.entry(session.pid).or_insert_with(|| {
                if system_sounds {
                    AppInfo { name: "System sounds".into(), icon: None }
                } else {
                    app_info::lookup(session.pid)
                }
            });
            apps.push(AppAudio {
                pid: session.pid,
                system_sounds,
                name: info.name.clone(),
                icon: info.icon.clone(),
                volume: percent(unsafe { session.volume.GetMasterVolume()? }),
                muted: unsafe { session.volume.GetMute()?.as_bool() },
                output,
            });
        }
        // Stop listening to sessions that are gone.
        self.sessions.retain(|id, session| {
            let keep = seen.contains(id);
            if !keep {
                let _ = unsafe { session.control.UnregisterAudioSessionNotification(&session.events) };
            }
            keep
        });
        // Windows reuses process ids, so a name is only good while its app is in the mixer.
        names.retain(|pid, _| apps.iter().any(|a| a.pid == *pid));
        let outputs = if router.is_some() { self.outputs.clone() } else { Vec::new() };
        Ok(MixerState { master: Some(master), device: self.name.clone(), apps, outputs })
    }

    /// The device an app is set to. One that's unplugged or disabled is cleared, so the app
    /// follows the default from then on rather than jumping back when it returns.
    fn route(&mut self, router: &Router, pid: u32) -> Option<String> {
        if let Some(route) = self.routes.get(&pid) {
            return route.clone();
        }
        let mut route = router.get(pid);
        if route.as_ref().is_some_and(|id| !self.outputs.iter().any(|o| &o.id == id)) {
            report(router.set(pid, None));
            route = None;
        }
        self.routes.insert(pid, route.clone());
        route
    }

    fn set_volume(&mut self, target: Target, percent: u8) -> Result<()> {
        let volume = f32::from(percent) / 100.0;
        match target {
            Target::Master => unsafe { self.endpoint.SetMasterVolumeLevelScalar(volume, ptr::null()) },
            Target::App(pid) => self.app_sessions(pid).map(|v| unsafe { v.SetMasterVolume(volume, ptr::null()) }).fold(Ok(()), Result::and),
        }
    }

    fn set_mute(&mut self, target: Target, muted: bool) -> Result<()> {
        match target {
            Target::Master => unsafe { self.endpoint.SetMute(muted, ptr::null()) },
            Target::App(pid) => self.app_sessions(pid).map(|v| unsafe { v.SetMute(muted, ptr::null()) }).fold(Ok(()), Result::and),
        }
    }

    fn app_sessions(&self, pid: u32) -> impl Iterator<Item = &ISimpleAudioVolume> {
        self.sessions.values().filter(move |s| s.pid == pid).map(|s| &s.volume)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            for session in self.sessions.values() {
                let _ = session.control.UnregisterAudioSessionNotification(&session.events);
            }
            for (manager, session_created) in &self.managers {
                let _ = manager.UnregisterSessionNotification(session_created);
            }
            let _ = self.endpoint.UnregisterControlChangeNotify(&self.endpoint_events);
        }
    }
}

// ---- Callbacks: each one just posts `Refresh` to the worker thread. ---------------------------

/// Master volume, a session's volume or state, or a new session: all mean "re-read".
#[implement(IAudioEndpointVolumeCallback, IAudioSessionNotification, IAudioSessionEvents)]
struct Notify(Sender<Msg>);

impl Notify_Impl {
    fn refresh(&self) -> Result<()> {
        let _ = self.0.send(Msg::Refresh);
        Ok(())
    }
}

impl IAudioEndpointVolumeCallback_Impl for Notify_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        self.refresh()
    }
}

impl IAudioSessionNotification_Impl for Notify_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> {
        self.refresh()
    }
}

impl IAudioSessionEvents_Impl for Notify_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> {
        self.refresh()
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> {
        self.refresh()
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        self.refresh()
    }
}

/// Output devices plugged in, removed, enabled or disabled, or a different default picked.
#[implement(IMMNotificationClient)]
struct DeviceEvents(Sender<Msg>);

impl IMMNotificationClient_Impl for DeviceEvents_Impl {
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eMultimedia {
            let _ = self.0.send(Msg::DeviceChanged);
        }
        Ok(())
    }
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        let _ = self.0.send(Msg::DeviceChanged);
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        let _ = self.0.send(Msg::DeviceChanged);
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        let _ = self.0.send(Msg::DeviceChanged);
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn percent_rounds_and_clamps() {
        assert_eq!(super::percent(0.0), 0);
        assert_eq!(super::percent(0.064), 6); // Windows reports 6% as about 0.06
        assert_eq!(super::percent(0.995), 100);
        assert_eq!(super::percent(1.0), 100);
        assert_eq!(super::percent(-0.1), 0);
        assert_eq!(super::percent(1.5), 100);
        assert_eq!(super::percent(f32::NAN), 0);
    }
}
