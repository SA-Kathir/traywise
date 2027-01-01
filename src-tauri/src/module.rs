//! The module contract. A module is one feature (like the volume mixer) that can be switched on
//! or off. A disabled module is never started: no threads, hooks or subscriptions.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::modules::audio_devices::AudioDevices;
use crate::modules::bluetooth::Bluetooth;
use crate::modules::displays::Displays;
use crate::modules::clock::Clock;
use crate::modules::focus::Focus;
use crate::modules::keep_awake::KeepAwake;
use crate::modules::now_playing::NowPlaying;
use crate::modules::power::Power;
use crate::modules::quick_toggles::QuickToggles;
use crate::modules::shortcuts::Shortcuts;
use crate::modules::system_monitor::SystemMonitor;
use crate::modules::volume_mixer::VolumeMixer;
use crate::modules::wifi::Wifi;
use crate::settings::Settings;

/// Every built-in module. The UI has a matching entry for each one in `src/modules/index.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum ModuleId {
    VolumeMixer,
    KeepAwake,
    AudioDevices,
    SystemMonitor,
    QuickToggles,
    NowPlaying,
    Wifi,
    Bluetooth,
    Power,
    Displays,
    Clock,
    Focus,
    Shortcuts,
}

/// For a Windows error people will see: its details go to the console, a plain sentence to the panel.
pub fn refused(what: &str, error: impl std::fmt::Display) -> String {
    eprintln!("{what}: {error}");
    "Windows didn't allow the change".into()
}

pub trait Module: Send {
    fn id(&self) -> ModuleId;
    /// Starts the module's work. Only called when the module is switched on.
    fn start(&mut self) -> Result<(), String>;
    /// Stops it and releases everything `start` took.
    fn stop(&mut self);
    /// Called after `start`, and whenever settings change while the module runs.
    fn apply_settings(&mut self, _settings: &Settings) {}
    /// Called while running, whenever the panel opens or closes.
    fn panel_visible(&mut self, _visible: bool) {}
}

/// All built-in modules, created but not started. Creating one must be cheap and do nothing.
fn registry(app: &AppHandle) -> Vec<Box<dyn Module>> {
    vec![
        Box::new(VolumeMixer::new(app.clone())),
        Box::new(KeepAwake::new(app.clone())),
        Box::new(AudioDevices::new(app.clone())),
        Box::new(SystemMonitor::new(app.clone())),
        Box::new(QuickToggles::new(app.clone())),
        Box::new(NowPlaying::new(app.clone())),
        Box::new(Wifi::new(app.clone())),
        Box::new(Bluetooth::new(app.clone())),
        Box::new(Power::new(app.clone())),
        Box::new(Displays::new(app.clone())),
        Box::new(Clock::new(app.clone())),
        Box::new(Focus::new(app.clone())),
        Box::new(Shortcuts::new(app.clone())),
    ]
}

struct Slot {
    module: Box<dyn Module>,
    running: bool,
}

pub struct Modules {
    slots: Mutex<Vec<Slot>>,
    /// Whether the panel is open, so a module switched on while it's open knows at once.
    visible: AtomicBool,
}

impl Modules {
    pub fn new(app: &AppHandle) -> Self {
        Self::with(registry(app))
    }

    fn with(modules: Vec<Box<dyn Module>>) -> Self {
        let slots = modules.into_iter().map(|module| Slot { module, running: false }).collect();
        Self { slots: Mutex::new(slots), visible: AtomicBool::new(false) }
    }

    /// Starts the enabled modules that aren't running, and stops the running ones that were disabled.
    pub fn apply(&self, settings: &Settings) {
        for slot in self.slots.lock().unwrap().iter_mut() {
            let wanted = settings.enabled_modules.contains(&slot.module.id());
            if wanted && !slot.running {
                match slot.module.start() {
                    Ok(()) => {
                        slot.running = true;
                        if self.visible.load(Ordering::Relaxed) {
                            slot.module.panel_visible(true);
                        }
                    }
                    Err(e) => eprintln!("module {:?} failed to start: {e}", slot.module.id()),
                }
            } else if !wanted && slot.running {
                slot.module.stop();
                slot.running = false;
            }
            if slot.running {
                slot.module.apply_settings(settings);
            }
        }
    }

    /// Tells the running modules the panel opened or closed. Only a change is passed on: from the screen
    /// edge this is called twice (warming up, then opening), and opening work like reading the monitors is slow.
    pub fn panel_visible(&self, visible: bool) {
        let mut slots = self.slots.lock().unwrap();
        if self.visible.swap(visible, Ordering::Relaxed) == visible {
            return;
        }
        for slot in slots.iter_mut().filter(|s| s.running) {
            slot.module.panel_visible(visible);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    struct Fake(Arc<Mutex<Vec<&'static str>>>);
    impl Module for Fake {
        fn id(&self) -> ModuleId {
            ModuleId::VolumeMixer
        }
        fn start(&mut self) -> Result<(), String> {
            self.0.lock().unwrap().push("start");
            Ok(())
        }
        fn stop(&mut self) {
            self.0.lock().unwrap().push("stop");
        }
        fn apply_settings(&mut self, _: &Settings) {
            self.0.lock().unwrap().push("settings");
        }
        fn panel_visible(&mut self, visible: bool) {
            self.0.lock().unwrap().push(if visible { "shown" } else { "hidden" });
        }
    }

    #[test]
    fn starts_and_stops_only_on_change() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let modules = Modules::with(vec![Box::new(Fake(calls.clone()))]);
        let enabled = |enabled_modules| Settings { enabled_modules, ..Settings::default() };
        modules.apply(&enabled(vec![])); // disabled from the start: never started
        modules.apply(&enabled(vec![ModuleId::VolumeMixer]));
        modules.apply(&enabled(vec![ModuleId::VolumeMixer])); // already running: no second start
        modules.apply(&enabled(vec![]));
        modules.apply(&enabled(vec![])); // already stopped: no second stop
        assert_eq!(*calls.lock().unwrap(), ["start", "settings", "settings", "stop"]);
    }

    #[test]
    fn started_while_open_is_told_at_once() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let modules = Modules::with(vec![Box::new(Fake(calls.clone()))]);
        modules.panel_visible(true); // not running yet: nothing to tell
        modules.apply(&Settings { enabled_modules: vec![ModuleId::VolumeMixer], ..Settings::default() });
        modules.panel_visible(false);
        assert_eq!(*calls.lock().unwrap(), ["start", "shown", "settings", "hidden"]);
    }

    #[test]
    fn told_of_the_panel_only_on_change() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let modules = Modules::with(vec![Box::new(Fake(calls.clone()))]);
        modules.apply(&Settings { enabled_modules: vec![ModuleId::VolumeMixer], ..Settings::default() });
        modules.panel_visible(false); // already closed
        modules.panel_visible(true); // warmed up at the screen edge
        modules.panel_visible(true); // then opened
        modules.panel_visible(false);
        modules.panel_visible(false); // the mouse leaves the edge after it closed
        modules.panel_visible(true); // the next open is told again
        assert_eq!(*calls.lock().unwrap(), ["start", "settings", "shown", "hidden", "shown"]);
    }
}
