mod audio;
mod module;
mod radios;
mod modules;
mod settings;
mod shell;
mod updater;

use tauri::Manager;
use tauri_specta::{collect_commands, collect_events};

/// Everything the UI can call or listen to. `src/bindings.ts` is generated from this list.
fn bindings() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::new()
        .commands(collect_commands![
            shell::panel::panel_painted,
            shell::panel::panel_ready,
            shell::panel::close_panel,
            shell::panel::quit,
            shell::panel::hide_panel,
            shell::panel::glass_shapes,
            shell::panel::panel_shortcut_works,
            shell::panel::open_panel,
            shell::power_menu::power_action,
            shell::power_menu::power_screen_off_sleeps,
            settings::get_settings,
            settings::set_settings,
            settings::get_autostart,
            settings::set_autostart,
            updater::update_available,
            updater::update_check,
            updater::update_install,
            updater::open_release_notes,
            modules::volume_mixer::mixer_state,
            modules::volume_mixer::mixer_set_volume,
            modules::volume_mixer::mixer_set_mute,
            modules::volume_mixer::mixer_set_output,
            modules::volume_mixer::mixer_reset_outputs,
            modules::keep_awake::keep_awake_state,
            modules::keep_awake::keep_awake_set_mode,
            modules::keep_awake::keep_awake_set_display,
            modules::focus::focus_state,
            modules::focus::focus_set,
            modules::focus::focus_start,
            modules::focus::focus_control,
            modules::audio_devices::audio_devices_state,
            modules::audio_devices::audio_devices_set_output,
            modules::audio_devices::audio_devices_set_input,
            modules::audio_devices::audio_devices_mute_mics,
            modules::system_monitor::system_monitor_state,
            modules::power::power_state,
            modules::power::power_set_mode,
            modules::displays::displays_state,
            modules::displays::displays_set_brightness,
            modules::displays::displays_set_refresh,
            modules::displays::displays_set_project,
            modules::quick_toggles::quick_toggles_state,
            modules::quick_toggles::quick_toggles_connectivity,
            modules::quick_toggles::quick_toggles_set_dark,
            modules::quick_toggles::quick_toggles_set_desktop_icons,
            modules::quick_toggles::quick_toggles_lock,
            modules::quick_toggles::quick_toggles_set_airplane,
            modules::quick_toggles::quick_toggles_set_hotspot,
            modules::now_playing::now_playing_state,
            modules::now_playing::now_playing_control,
            modules::wifi::wifi_state,
            modules::wifi::wifi_scan,
            modules::wifi::wifi_set_on,
            modules::wifi::wifi_connect,
            modules::wifi::wifi_disconnect,
            modules::bluetooth::bluetooth_state,
            modules::bluetooth::bluetooth_set_on,
            modules::bluetooth::bluetooth_connect,
            radios::open_settings,
        ])
        .events(collect_events![
            shell::panel::PanelShown,
            shell::panel::ShowSettings,
            updater::UpdateAvailable,
            updater::UpdateProgress,
            modules::volume_mixer::MixerChanged,
            modules::keep_awake::KeepAwakeChanged,
            modules::focus::FocusChanged,
            modules::audio_devices::AudioDevicesChanged,
            modules::system_monitor::SystemSampled,
            modules::power::PowerChanged,
            modules::displays::DisplaysChanged,
            modules::quick_toggles::QuickTogglesChanged,
            modules::now_playing::NowPlayingChanged,
            modules::wifi::WifiChanged,
            modules::bluetooth::BluetoothChanged,
        ])
}

/// Rewrites `src/bindings.ts` if it no longer matches the Rust side. Returns whether it changed.
/// Debug builds only: it writes into the source tree.
#[cfg(debug_assertions)]
fn export_bindings(bindings: &tauri_specta::Builder<tauri::Wry>) -> bool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/bindings.ts");
    let fresh_path = std::env::temp_dir().join(format!("traywise-bindings-{}.ts", std::process::id()));
    bindings
        .export(specta_typescript::Typescript::default(), &fresh_path)
        .expect("failed to export TypeScript bindings");
    let fresh = std::fs::read_to_string(&fresh_path).expect("failed to read exported bindings");
    let _ = std::fs::remove_file(&fresh_path);
    // Git on Windows may have checked the file out with CRLF line endings; that isn't staleness.
    let current = std::fs::read_to_string(path).unwrap_or_default().replace("\r\n", "\n");
    if current == fresh {
        return false;
    }
    std::fs::write(path, fresh).expect("failed to write src/bindings.ts");
    true
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let bindings = bindings();
    #[cfg(debug_assertions)]
    export_bindings(&bindings);

    tauri::Builder::default()
        // Must be the first plugin. A second launch exits at once and opens this copy's panel.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| shell::panel::open(app)))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        // Registers nothing by itself: the panel adds its open/close shortcut at startup, and Audio
        // devices its mute shortcut only while it runs.
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(bindings.invoke_handler())
        .setup(move |app| {
            bindings.mount_events(app);
            // The tray first: modules mark its icon (muted, keeping awake) as soon as they start.
            shell::tray::create(app.handle())?;
            // Then settings and modules, before the panel: its UI asks for settings as soon as it loads.
            let settings = settings::SettingsState::load(app.handle())?;
            let modules = module::Modules::new(app.handle());
            modules.apply(&settings.get());
            shell::tray::apply_settings(app.handle(), &settings.get());
            app.manage(settings);
            app.manage(modules);
            app.manage(updater::UpdateState::default());
            updater::check(app.handle());
            modules::power::watch_energy_saver();
            modules::power::watch_wake(app.handle());
            shell::panel::create(app)?;
            shell::edge::apply(app.handle(), &app.state::<settings::SettingsState>().get());
            let keys = app.state::<settings::SettingsState>().get().panel_shortcut;
            let _ = shell::panel::set_shortcut(app.handle(), &keys); // (says why itself; Settings shows it)
            #[cfg(feature = "autotest")]
            shell::panel::autotest(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        // Quitting or Windows shutting down or signing out. Installing an update never gets here
        // (see `updater::check`).
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                modules::focus::leaving(app);
            }
        });
}

#[cfg(test)]
mod tests {
    /// Fails (and regenerates the file) when someone changed a command or event without
    /// updating `src/bindings.ts`. Run `cargo test` again after committing the new file.
    #[test]
    fn bindings_are_up_to_date() {
        assert!(
            !super::export_bindings(&super::bindings()),
            "src/bindings.ts was stale; it has been regenerated, review and commit it"
        );
    }
}
