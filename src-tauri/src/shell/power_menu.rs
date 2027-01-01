//! The panel's power menu: lock, sleep, turn the screen off, sign out, restart and shut down.

use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SC_MONITORPOWER, WM_SYSCOMMAND};

use super::panel;
use crate::module::refused;
use crate::modules::keep_awake::modern_standby;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum PowerAction {
    Lock,
    Sleep,
    ScreenOff,
    SignOut,
    Restart,
    ShutDown,
}

/// What Windows' own shutdown.exe is told. Without a delay and without /f, apps with unsaved work can still
/// ask about it. Shut down is the Start menu's kind (/hybrid: a faster next start).
fn shutdown_args(action: PowerAction) -> Option<&'static [&'static str]> {
    match action {
        PowerAction::SignOut => Some(&["/l"]),
        PowerAction::Restart => Some(&["/r", "/t", "0"]),
        PowerAction::ShutDown => Some(&["/s", "/hybrid", "/t", "0"]),
        _ => None,
    }
}

/// Whether this PC sleeps by itself when its screen turns off (Modern Standby): Sleep and Screen off are one there.
#[tauri::command]
#[specta::specta]
pub fn power_screen_off_sleeps() -> bool {
    modern_standby()
}

#[tauri::command]
#[specta::specta]
pub fn power_action(app: AppHandle, action: PowerAction) -> Result<(), String> {
    if let Some(args) = shutdown_args(action) {
        // By its full path, so nothing else named shutdown.exe can stand in.
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let started = Command::new(format!(r"{windows}\System32\shutdown.exe")).args(args).creation_flags(CREATE_NO_WINDOW.0).spawn();
        return started.map(drop).map_err(|e| refused("power", e));
    }
    panel::close_panel(app.clone());
    if action == PowerAction::Lock {
        return unsafe { LockWorkStation() }.map_err(|e| refused("lock", e));
    }
    std::thread::spawn(move || {
        // The mouse is still settling from the click, which would wake the screen at once.
        std::thread::sleep(Duration::from_millis(700));
        if action == PowerAction::Sleep && !modern_standby() {
            if !unsafe { SetSuspendState(false, false, false) } {
                eprintln!("power: sleep: {}", windows::core::Error::from_thread());
            }
        } else if let Some(Ok(hwnd)) = app.get_webview_window(panel::LABEL).map(|w| w.hwnd()) {
            // Windows' own handling of a window's "monitor power" command; 2 is off.
            let _ = unsafe { PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2)) };
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_forced_closed() {
        for action in [PowerAction::SignOut, PowerAction::Restart, PowerAction::ShutDown] {
            let args = shutdown_args(action).unwrap();
            assert!(!args.contains(&"/f"), "{action:?}");
            // A delay above 0 would force too.
            assert!(args.iter().position(|a| *a == "/t").is_none_or(|i| args[i + 1] == "0"), "{action:?}");
        }
        assert!(shutdown_args(PowerAction::Lock).is_none());
        assert!(shutdown_args(PowerAction::Sleep).is_none());
        assert!(shutdown_args(PowerAction::ScreenOff).is_none());
    }
}
