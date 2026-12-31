//! Update checks against the latest GitHub release (the endpoint and public key are in tauri.conf.json).
//! Checks at startup, then when the panel closes if a day has passed: no timers, nothing while idle.
//! Settings has a button to check at once. Nothing installs without the user clicking Install.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use tauri_specta::Event;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR};

use crate::modules::focus;
use crate::settings::SettingsState;
use crate::shell::{panel, tray};

const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// How long GitHub may stay silent.
const STALLED: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct UpdateState {
    last_check: Mutex<Option<Instant>>,
    found: Mutex<Option<Update>>,
}

/// Sent to the UI when a newer version is found. The payload is its version, like "0.2.0".
#[derive(Clone, serde::Serialize, specta::Type, tauri_specta::Event)]
pub struct UpdateAvailable(pub String);

/// Download progress as a whole percent, 0 to 100. 100 means the download is done and the installer is starting.
#[derive(Clone, serde::Serialize, specta::Type, tauri_specta::Event)]
pub struct UpdateProgress(pub u8);

/// Checks in the background unless switched off, already found, or checked within the last day.
pub fn check(app: &AppHandle) {
    let state = app.state::<UpdateState>();
    if !app.state::<SettingsState>().get().check_updates || state.found.lock().unwrap().is_some() {
        return;
    }
    {
        let mut last = state.last_check.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < INTERVAL) {
            return;
        }
        *last = Some(Instant::now());
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = look(&app).await {
            eprintln!("update check failed: {e}");
            // Offline, say: retry the next time the panel closes instead of a day later.
            *app.state::<UpdateState>().last_check.lock().unwrap() = None;
        }
    });
}

/// Asks GitHub for the latest version, keeps it if it's newer (and tells the UI), and returns it.
async fn look(app: &AppHandle) -> tauri_plugin_updater::Result<Option<String>> {
    // Starting the installer ends the process at once, so what has to happen on exit happens here.
    let leaving = app.clone();
    // Without these a connection that stalls would leave "Looking…" or the download hanging for good.
    let updater = app.updater_builder().configure_client(|c| c.connect_timeout(STALLED).read_timeout(STALLED)).on_before_exit(move || {
        focus::leaving(&leaving);
        leaving.cleanup_before_exit(); // what the plugin does when no hook is set
    });
    let Some(update) = updater.build()?.check().await? else { return Ok(None) };
    let version = update.version.clone();
    *app.state::<UpdateState>().found.lock().unwrap() = Some(update);
    let _ = UpdateAvailable(version.clone()).emit(app);
    Ok(Some(version))
}

/// The Check now button in Settings: looks at once, whenever the last check was and even with the daily
/// check switched off. Returns the newer version, or None when this is the latest.
#[tauri::command]
#[specta::specta]
pub async fn update_check(app: AppHandle) -> Result<Option<String>, String> {
    let found = look(&app).await.map_err(|e| {
        eprintln!("update check failed: {e}");
        "Couldn't reach GitHub"
    })?;
    *app.state::<UpdateState>().last_check.lock().unwrap() = Some(Instant::now());
    Ok(found)
}

/// The version of an update that's been found, if any.
#[tauri::command]
#[specta::specta]
pub fn update_available(state: State<UpdateState>) -> Option<String> {
    state.found.lock().unwrap().as_ref().map(|u| u.version.clone())
}

/// Opens a version's release page on GitHub in the browser. Nothing is fetched by Traywise itself.
#[tauri::command]
#[specta::specta]
pub fn open_release_notes(version: String) -> Result<(), String> {
    // The version ends up in a URL that Windows opens, so allow only what a version contains.
    if version.is_empty() || !version.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        return Err("not a version".into());
    }
    let url = format!("https://github.com/SA-Kathir/traywise/releases/tag/v{version}");
    unsafe { ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(url), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    Ok(())
}

/// Downloads the new version (reporting progress), then runs its installer silently. On success Traywise
/// exits and the installer starts the new version.
#[tauri::command]
#[specta::specta]
pub async fn update_install(app: AppHandle, state: State<'_, UpdateState>) -> Result<(), String> {
    let update = state.found.lock().unwrap().clone().ok_or("no update found")?;
    let (mut got, mut last) = (0u64, 0u8);
    let _ = UpdateProgress(0).emit(&app);
    let done = app.clone();
    let stayed = app.clone();
    let downloaded = Arc::new(AtomicBool::new(false));
    let finished = downloaded.clone();
    update
        .download_and_install(
            move |chunk, total| {
                got += chunk as u64;
                let pct = total.map_or(0, |t| (got * 100 / t.max(1)).min(99) as u8);
                if pct != last {
                    last = pct;
                    let _ = UpdateProgress(pct).emit(&app);
                }
            },
            move || {
                finished.store(true, Ordering::Relaxed);
                let _ = UpdateProgress(100).emit(&done);
            },
        )
        .await
        .map_err(|e| {
            focus::stayed(&stayed);
            // If it got as far as starting the installer, the tray icon and the panel are gone: bring them back,
            // so the error is seen.
            let app = stayed.clone();
            let _ = stayed.run_on_main_thread(move || {
                if app.tray_by_id(tray::ID).is_none() {
                    if let Err(e) = tray::create(&app) {
                        eprintln!("tray: couldn't bring the icon back: {e}");
                    }
                    panel::open(&app);
                }
            });
            eprintln!("update failed: {e}");
            if downloaded.load(Ordering::Relaxed) {
                "Windows couldn't start the installer. You can get the update from GitHub instead.".into()
            } else {
                "Couldn't download the update. Check your connection and try again.".into()
            }
        })
}
