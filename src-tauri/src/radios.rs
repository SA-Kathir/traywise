//! Windows' Wi-Fi and Bluetooth radios, shared by the Wi-Fi and Bluetooth modules, and the
//! Windows Settings pages they link to.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Win32::System::Com::CoIncrementMTAUsage;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

use crate::module::refused;

/// Keeps Windows' shared multithreaded apartment open for the app's lifetime, so any background
/// thread can make WinRT calls (radios, Wi-Fi, Bluetooth) without setting up and tearing down COM
/// around each one. Call before them; never on the UI's thread.
pub fn mta() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = unsafe { CoIncrementMTAUsage() };
    });
}

/// Runs work that waits on Windows (a Wi-Fi scan takes seconds) on a thread meant for waiting,
/// not on the async threads every command shares.
pub async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    tauri::async_runtime::spawn_blocking(work).await.expect("a blocking task panicked")
}

/// This PC's radios. Three modules ask within the same moment as the panel opens: they share one listing.
fn radios() -> windows::core::Result<Vec<Radio>> {
    static LAST: Mutex<Option<(Instant, Vec<Radio>)>> = Mutex::new(None);
    mta();
    let mut last = LAST.lock().unwrap();
    if let Some((at, list)) = last.as_ref()
        && at.elapsed() < Duration::from_secs(2)
    {
        return Ok(list.clone());
    }
    let list: Vec<Radio> = Radio::GetRadiosAsync()?.join()?.into_iter().collect();
    *last = Some((Instant::now(), list.clone()));
    Ok(list)
}

/// Whether this PC's radio of a kind is on; None if it has none.
pub fn radio_on(kind: RadioKind) -> Option<bool> {
    radio(kind).ok().flatten().map(|r| r.State() == Ok(RadioState::On))
}

/// Switches a radio on or off, like the toggles in Windows' quick settings.
pub fn set_radio(kind: RadioKind, on: bool) -> Result<(), String> {
    let set = || -> windows::core::Result<Result<(), String>> {
        if Radio::RequestAccessAsync()?.join()? != RadioAccessStatus::Allowed {
            return Ok(Err("Windows won't let apps switch radios (Settings › Privacy › Radios)".into()));
        }
        let Some(r) = radio(kind)? else { return Ok(Err("no such radio on this PC".into())) };
        let status = r.SetStateAsync(if on { RadioState::On } else { RadioState::Off })?.join()?;
        Ok(if status == RadioAccessStatus::Allowed { Ok(()) } else { Err(refused("radio", format!("{status:?}"))) })
    };
    mta();
    set().map_err(|e| refused("radio", e)).and_then(|r| r)
}

/// Airplane mode as Windows means it: every radio (Wi-Fi, Bluetooth, mobile) is off. None if this
/// PC has no radios, or Windows won't say.
pub fn airplane_mode() -> Option<bool> {
    let radios = radios().ok()?;
    let mut any = false;
    for r in radios {
        any = true;
        if r.State() == Ok(RadioState::On) {
            // Airplane mode is over, whoever ended it: what was on before it no longer matters.
            WERE_ON.lock().unwrap().clear();
            return Some(false);
        }
    }
    any.then_some(true)
}

/// The names of the radios that were on when Traywise switched airplane mode on. Empty when it didn't.
static WERE_ON: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Whether switching airplane mode off switches this radio on: those that were on before, or every one
/// when Traywise doesn't know (it was switched on in Windows, or before a restart).
fn comes_back(name: &str, were_on: &[String]) -> bool {
    were_on.is_empty() || were_on.iter().any(|n| n == name)
}

/// Turns airplane mode on (every radio off) or off (the radios that were on before), like Windows' own toggle.
pub fn set_airplane_mode(on: bool) -> Result<(), String> {
    let set = || -> windows::core::Result<Result<(), String>> {
        if Radio::RequestAccessAsync()?.join()? != RadioAccessStatus::Allowed {
            return Ok(Err("Windows won't let apps switch radios (Settings › Privacy › Radios)".into()));
        }
        let radios: Vec<Radio> = Radio::GetRadiosAsync()?.join()?.into_iter().collect();
        let name = |r: &Radio| r.Name().map(|n| n.to_string()).unwrap_or_default();
        let mut were_on = WERE_ON.lock().unwrap();
        if on {
            *were_on = radios.iter().filter(|r| r.State() == Ok(RadioState::On)).map(name).collect();
        }
        let set = |r: &Radio, state| -> windows::core::Result<RadioAccessStatus> { r.SetStateAsync(state)?.join() };
        // Every radio gets its turn; the first that wouldn't switch is the one reported.
        let mut result = Ok(());
        for r in radios.iter().filter(|r| on || comes_back(&name(r), &were_on)) {
            let refused = match set(r, if on { RadioState::Off } else { RadioState::On }) {
                Ok(RadioAccessStatus::Allowed) => continue,
                Ok(status) => refused("radio", format!("{status:?}")),
                Err(e) => refused("radio", e),
            };
            result = result.and(Err(refused));
        }
        // Half in airplane mode isn't airplane mode: back to how it was.
        if on && result.is_err() {
            for r in radios.iter().filter(|r| were_on.contains(&name(r))) {
                let _ = set(r, RadioState::On);
            }
        }
        if !on || result.is_err() {
            were_on.clear();
        }
        Ok(result)
    };
    mta();
    set().map_err(|e| refused("radio", e)).and_then(|r| r)
}

/// This PC's first radio of a kind, if it has one.
fn radio(kind: RadioKind) -> windows::core::Result<Option<Radio>> {
    Ok(radios()?.into_iter().find(|r| r.Kind() == Ok(kind)))
}

/// The Windows Settings pages the UI can open: only these, never an arbitrary link.
#[derive(Clone, Copy, Debug, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum SettingsPage {
    /// Privacy › Location: where Wi-Fi names are allowed.
    Location,
    /// The Wi-Fi network list, for networks that need more than a password.
    Wifi,
    /// Bluetooth & devices, to pair a new device.
    Bluetooth,
    /// Power & battery › Energy saver, which apps can read but not switch.
    EnergySaver,
    // The Windows shortcuts tiles.
    NightLight,
    Update,
    Apps,
    StartupApps,
    DefaultApps,
    Storage,
    Display,
    Mouse,
    Printers,
    Vpn,
    Personalise,
    About,
}

#[tauri::command]
#[specta::specta]
pub fn open_settings(page: SettingsPage) {
    let uri = match page {
        SettingsPage::Location => w!("ms-settings:privacy-location"),
        SettingsPage::Wifi => w!("ms-availablenetworks:"),
        SettingsPage::Bluetooth => w!("ms-settings:bluetooth"),
        SettingsPage::EnergySaver => w!("ms-settings:batterysaver"),
        SettingsPage::NightLight => w!("ms-settings:nightlight"),
        SettingsPage::Update => w!("ms-settings:windowsupdate"),
        SettingsPage::Apps => w!("ms-settings:appsfeatures"),
        SettingsPage::StartupApps => w!("ms-settings:startupapps"),
        SettingsPage::DefaultApps => w!("ms-settings:defaultapps"),
        SettingsPage::Storage => w!("ms-settings:storagesense"),
        SettingsPage::Display => w!("ms-settings:display"),
        SettingsPage::Mouse => w!("ms-settings:mousetouchpad"),
        SettingsPage::Printers => w!("ms-settings:printers"),
        SettingsPage::Vpn => w!("ms-settings:network-vpn"),
        SettingsPage::Personalise => w!("ms-settings:personalization"),
        SettingsPage::About => w!("ms-settings:about"),
    };
    unsafe { ShellExecuteW(None, &HSTRING::from("open"), uri, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
}

#[cfg(test)]
mod tests {
    #[test]
    fn airplane_mode_off_brings_back_what_was_on() {
        let wifi = ["Wi-Fi".to_string()];
        assert!(super::comes_back("Wi-Fi", &wifi));
        assert!(!super::comes_back("Bluetooth", &wifi), "it was off before");
        assert!(super::comes_back("Bluetooth", &[]), "not known: every radio");
    }
}
