//! Quick toggles: dark mode, desktop icons, and locking the screen.
//!
//! Nothing runs in the background. Each tile reads or changes a Windows setting when it's used,
//! and the state is re-read each time the panel opens, in case it was changed elsewhere.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use windows::Win32::Foundation::{ERROR_SUCCESS, HWND, LPARAM, WPARAM};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetParent, HWND_BROADCAST, IsWindowVisible, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
    WM_COMMAND, WM_SETTINGCHANGE,
};
use windows::core::{PCWSTR, w};

use windows::Networking::Connectivity::NetworkInformation;
use windows::Networking::NetworkOperators::{
    NetworkOperatorTetheringManager, TetheringCapability, TetheringOperationStatus, TetheringOperationalState,
};

use crate::module::{Module, ModuleId, refused};
use crate::radios::{airplane_mode, blocking, mta, set_airplane_mode};
use crate::settings::SettingsState;

const PERSONALIZE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
/// The desktop's own "Show desktop icons" menu command.
const TOGGLE_DESKTOP_ICONS: usize = 0x7402;

#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct QuickTogglesState {
    /// Apps and Windows itself (taskbar, Start) in dark mode.
    pub dark: bool,
    pub desktop_icons: bool,
    /// Every radio off. None until first read (it waits on Windows, so it comes a moment after the
    /// rest), or if this PC has no radios.
    pub airplane: Option<bool>,
    /// Windows' Mobile hotspot, shared from the internet connection. None until read, or if this PC
    /// can't share one.
    pub hotspot: Option<bool>,
}

/// Sent after a toggle, and each time the panel opens.
#[derive(Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct QuickTogglesChanged(pub QuickTogglesState);

pub struct QuickToggles {
    app: AppHandle,
}

impl QuickToggles {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl Module for QuickToggles {
    fn id(&self) -> ModuleId {
        ModuleId::QuickToggles
    }

    fn start(&mut self) -> Result<(), String> {
        Ok(()) // nothing to start: no thread, no subscriptions
    }

    fn stop(&mut self) {}

    fn panel_visible(&mut self, visible: bool) {
        if visible {
            publish(&self.app);
            // The radios and the hotspot make Windows wait: their part comes in a moment later, and only for a
            // board that shows them. (A tile just added asks by itself: `quick_toggles_connectivity`.)
            let pages = self.app.state::<SettingsState>().get().pages;
            if pages.iter().flatten().flatten().any(|t| t.id == "quick-toggles/airplane" || t.id == "quick-toggles/hotspot") {
                let app = self.app.clone();
                std::thread::spawn(move || publish_connectivity(&app));
            }
        }
    }
}

/// The last airplane and hotspot readings, so every later read of the state carries them: the
/// panel asks for the state while the radios are still being read, and that answer must not wipe
/// out what the readings publish.
static CONNECTIVITY: Mutex<(Option<bool>, Option<bool>)> = Mutex::new((None, None));

fn publish(app: &AppHandle) {
    let _ = QuickTogglesChanged(read()).emit(app);
}

/// Like `publish`, with the airplane and hotspot readings too. Waits on Windows: not on the UI's thread.
fn publish_connectivity(app: &AppHandle) {
    *CONNECTIVITY.lock().unwrap() = (airplane_mode(), hotspot_on());
    publish(app);
}

fn read() -> QuickTogglesState {
    // One lock: taking it twice in the same expression would wait for itself forever.
    let (airplane, hotspot) = *CONNECTIVITY.lock().unwrap();
    QuickTogglesState {
        dark: dword(PERSONALIZE, w!("AppsUseLightTheme")) == Some(0),
        // If the desktop can't be found, say shown: that's Windows' default.
        desktop_icons: desktop_icons().is_none_or(|list| unsafe { IsWindowVisible(list) }.as_bool()),
        airplane,
        hotspot,
    }
}

/// Reads airplane mode and the hotspot, for a tile that has just appeared. The answer comes as an event.
#[tauri::command]
#[specta::specta]
pub async fn quick_toggles_connectivity(app: AppHandle) {
    blocking(move || publish_connectivity(&app)).await
}

#[tauri::command]
#[specta::specta]
pub fn quick_toggles_state() -> QuickTogglesState {
    read()
}

/// Switches apps and Windows itself between dark and light, like Settings > Personalization > Colors.
#[tauri::command]
#[specta::specta]
pub fn quick_toggles_set_dark(app: AppHandle, dark: bool) -> Result<(), String> {
    let light = u32::from(!dark);
    set_dword(PERSONALIZE, w!("AppsUseLightTheme"), light)?;
    set_dword(PERSONALIZE, w!("SystemUsesLightTheme"), light)?;
    // Tell every window the theme changed. A window that's hung can hold this up, so not on the
    // UI's thread.
    std::thread::spawn(move || {
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(0),
                LPARAM(w!("ImmersiveColorSet").as_ptr() as isize),
                SMTO_ABORTIFHUNG,
                200,
                None,
            )
        };
        publish(&app);
    });
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn quick_toggles_set_desktop_icons(app: AppHandle, show: bool) -> Result<(), String> {
    let list = desktop_icons().ok_or("couldn't find the desktop")?;
    if unsafe { IsWindowVisible(list) }.as_bool() != show {
        // The desktop's own command, so Windows remembers the choice as if it were picked by hand.
        let view = unsafe { GetParent(list) }.map_err(|e| refused("desktop icons", e))?;
        // (Not for ever: this is the UI's thread, and Explorer may be hung.)
        unsafe { SendMessageTimeoutW(view, WM_COMMAND, WPARAM(TOGGLE_DESKTOP_ICONS), LPARAM(0), SMTO_ABORTIFHUNG, 1000, None) };
    }
    publish(&app);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn quick_toggles_set_airplane(app: AppHandle, on: bool) -> Result<(), String> {
    blocking(move || {
        let done = set_airplane_mode(on);
        publish_connectivity(&app);
        done
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn quick_toggles_set_hotspot(app: AppHandle, on: bool) -> Result<(), String> {
    blocking(move || {
        let done = set_hotspot(on);
        publish_connectivity(&app);
        done
    })
    .await
}

/// The tethering manager for the connection the PC reaches the internet through, if it can share it.
fn tethering() -> windows::core::Result<Option<NetworkOperatorTetheringManager>> {
    mta();
    let profile = NetworkInformation::GetInternetConnectionProfile()?;
    if NetworkOperatorTetheringManager::GetTetheringCapabilityFromConnectionProfile(&profile)? != TetheringCapability::Enabled {
        return Ok(None);
    }
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&profile).map(Some)
}

fn hotspot_on() -> Option<bool> {
    let manager = tethering().ok()??;
    Some(manager.TetheringOperationalState() == Ok(TetheringOperationalState::On))
}

fn set_hotspot(on: bool) -> Result<(), String> {
    let manager = tethering().ok().flatten().ok_or("this PC has no internet connection it can share")?;
    let result = if on { manager.StartTetheringAsync() } else { manager.StopTetheringAsync() }
        .and_then(|op| op.join())
        .map_err(|e| refused("hotspot", e))?;
    match result.Status().map_err(|e| refused("hotspot", e))? {
        TetheringOperationStatus::Success => Ok(()),
        status => {
            eprintln!("hotspot: {status:?}");
            Err(format!("Windows couldn't {} it. Try Windows' own settings.", if on { "start" } else { "stop" }))
        }
    }
}

#[tauri::command]
#[specta::specta]
pub fn quick_toggles_lock() -> Result<(), String> {
    unsafe { LockWorkStation() }.map_err(|e| refused("lock", e))
}

/// The desktop's icon list. It lives in Progman, or in a WorkerW window when a wallpaper
/// slideshow or animation is running.
fn desktop_icons() -> Option<HWND> {
    let in_view = |parent: HWND| unsafe {
        let view = FindWindowExW(Some(parent), None, w!("SHELLDLL_DefView"), PCWSTR::null()).ok()?;
        FindWindowExW(Some(view), None, w!("SysListView32"), PCWSTR::null()).ok()
    };
    let progman = unsafe { FindWindowW(w!("Progman"), PCWSTR::null()) }.ok()?;
    if let Some(list) = in_view(progman) {
        return Some(list);
    }
    let mut worker = None;
    loop {
        let next = unsafe { FindWindowExW(None, worker, w!("WorkerW"), PCWSTR::null()) }.ok()?;
        if let Some(list) = in_view(next) {
            return Some(list);
        }
        worker = Some(next);
    }
}

fn dword(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut value, mut size) = (0u32, 4u32);
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some(&mut value as *mut u32 as *mut _), Some(&mut size))
    };
    (status == ERROR_SUCCESS).then_some(value)
}

fn set_dword(key: PCWSTR, name: PCWSTR, value: u32) -> Result<(), String> {
    let status =
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD.0, Some(&value as *const u32 as *const _), 4) };
    status.ok().map_err(|e| refused("setting", e))
}
