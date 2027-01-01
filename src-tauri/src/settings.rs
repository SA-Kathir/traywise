//! User settings, saved as JSON in `%APPDATA%\Traywise\settings.json`.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::module::{ModuleId, Modules, refused};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub enabled_modules: Vec<ModuleId>,
    pub look: Look,
    /// Dot only: no panel background, so the cards float over the desktop. (Tint had this too until 0.4; an old file may still say true.)
    pub transparent: bool,
    /// Tint (called Liquid in the code): cards in one even hue (the default), instead of lighter at the top left fading darker.
    pub single_hue: bool,
    pub preset: Preset,
    /// Dot: the accent colour.
    pub accent: Accent,
    /// Glass: the accent colour (its own choice, so Dot's default red doesn't leak in; blue by default).
    pub glass_accent: Accent,
    /// Glass: no blur behind the panel; only the tiles, the header and the tab bar are glass, floating over the desktop.
    pub glass_clear: bool,
    /// Glass: Vivid (accent rims, tinted lit tiles, shadows) instead of the default Soft.
    pub glass_vivid: bool,
    /// Glass: where it shows your wallpaper, whatever window is behind the panel.
    pub glass_wallpaper: GlassWallpaper,
    /// A line under each page's title with what matters there now.
    pub title_line: bool,
    /// Dot: a plain gradient behind the tiles instead of the dot grid.
    pub plain_background: bool,
    /// Global shortcut that mutes or unmutes every microphone (Audio devices), like "Ctrl+Alt+M".
    pub mic_shortcut: String,
    /// Audio devices: what to do when the output you were using is unplugged or disconnects and Windows falls
    /// back to another (headphones out, speakers on).
    pub on_disconnect: OnDisconnect,
    /// Keep awake: let the PC sleep while it's on battery with little left.
    pub keep_awake_low_battery: bool,
    /// Global shortcut that opens or closes the panel, like "Ctrl+Alt+T".
    pub panel_shortcut: String,
    /// Whether Traywise asks GitHub for a newer version (at startup and about once a day).
    pub check_updates: bool,
    /// Whether first-run setup (pick a look, then modules) is done.
    pub onboarded: bool,
    /// The home board's pages, each with its own tiles. None until it's first changed: the UI shows
    /// its default board as one page. (A 0.2 file's single `board` becomes page 1 when read.)
    pub pages: Option<Vec<Vec<BoardTile>>>,
    /// Home board: tiles fill gaps (true), or stay where they're put (false).
    pub auto_arrange: bool,
    /// System monitor: the readings a 4×1 or 4×2 tile shows (left then right) until it's given its own.
    pub monitor_readings: [Reading; 2],
    /// Resting the mouse on the middle of the screen's left or right edge (`edge_side`) opens the panel.
    pub edge_open: bool,
    /// With `edge_open`, a small pill on the edge shows where.
    pub edge_handle: bool,
    /// With `edge_open`: which side of the screen it's on.
    pub edge_side: EdgeSide,
    /// With `edge_handle`: the pill is in the accent colour, not grey.
    pub edge_handle_accent: bool,
    /// Clock: a second time zone its wider tiles show, like "Europe/London". None for none.
    pub clock_zone: Option<String>,
    pub clock_style: ClockStyle,
    /// Focus: play a soft chime when a focus or rest phase ends.
    pub focus_chime: bool,
    /// The version whose "What's new" note was last shown (or that was first installed). None on a fresh install.
    pub last_seen_version: Option<String>,
    /// Focus: how its tiles draw the countdown.
    pub focus_style: FocusStyle,
    /// Focus: saved "focus / rest" lengths in minutes; the tile shows the first two, the first is the default.
    pub focus_presets: Vec<FocusPreset>,
    /// Focus: the long rest after the fourth round, in minutes.
    pub focus_long_rest: u32,
    /// Focus: start each phase by itself, instead of waiting for a tap.
    pub focus_auto_next: bool,
    /// Focus: switch Do not disturb on while focusing (and off when the phase ends).
    pub focus_dnd_focus: bool,
    /// Focus: keep Do not disturb on during rests too.
    pub focus_dnd_rest: bool,
}

/// What Audio devices does when your headphones disconnect and the sound moves to the speakers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OnDisconnect {
    Nothing,
    /// Lowers the speakers to a quiet level if they're louder.
    Quiet,
    /// Pauses whatever is playing.
    Pause,
}

/// Where the Glass look shows your wallpaper.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum GlassWallpaper {
    /// In the tiles, while what is behind the panel is plain (an empty window has nothing to bend).
    #[default]
    Tiles,
    /// Always, as a tray behind the tiles.
    Tray,
    Off,
}

/// How the Focus tiles draw the countdown.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum FocusStyle {
    /// A half ring of dots.
    Arc,
    /// An hourglass of dots.
    Hourglass,
}

/// A saved focus and rest length, in minutes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FocusPreset {
    pub focus: u32,
    pub rest: u32,
}

/// A reading the system monitor graphs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Reading {
    Cpu,
    Memory,
    Download,
    Upload,
    Gpu,
}

/// How the clock tile draws the time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ClockStyle {
    /// Dot-matrix digits.
    Digital,
    /// A round face of dots, with dot hands.
    Analogue,
}

/// A tile on the home board: `w` × `h` grid cells, with its top-left cell at column `x`, row `y`.
/// `id` is "<module id>/<kind>"; the kinds are the UI's (`tiles` in src/modules), so Rust doesn't check them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct BoardTile {
    pub id: String,
    pub w: u32,
    pub h: u32,
    pub x: u32,
    pub y: u32,
    /// Only for the system monitor's wide tile: what its left and right sides show. None uses `monitor_readings`.
    #[serde(default)]
    pub readings: Option<[Reading; 2]>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled_modules: vec![ModuleId::VolumeMixer],
            look: Look::Dot,
            transparent: false,
            single_hue: true,
            preset: Preset::Ocean,
            accent: Accent::Red,
            glass_accent: Accent::Blue,
            glass_clear: false,
            glass_vivid: false,
            glass_wallpaper: GlassWallpaper::Tiles,
            title_line: true,
            plain_background: true,
            mic_shortcut: "Ctrl+Alt+M".into(),
            on_disconnect: OnDisconnect::Nothing,
            keep_awake_low_battery: false,
            panel_shortcut: "Ctrl+Alt+T".into(),
            check_updates: true,
            onboarded: false,
            pages: None,
            auto_arrange: true,
            monitor_readings: [Reading::Cpu, Reading::Memory],
            edge_open: false,
            edge_handle: false,
            edge_side: EdgeSide::Right,
            edge_handle_accent: false,
            clock_zone: None,
            clock_style: ClockStyle::Digital,
            focus_chime: true,
            last_seen_version: None,
            focus_style: FocusStyle::Arc,
            focus_presets: vec![FocusPreset { focus: 25, rest: 5 }, FocusPreset { focus: 50, rest: 10 }],
            focus_long_rest: 15,
            focus_auto_next: true,
            focus_dnd_focus: true,
            focus_dnd_rest: false,
        }
    }
}

/// Which side of the screen the panel opens from, when it opens from an edge.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum EdgeSide {
    Left,
    Right,
}

/// How the panel is drawn. The styles are in `src/shell/liquid.css`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Look {
    /// Monochrome tiles over a dot grid, one accent colour and dot-matrix numbers (docs/design-system.md).
    Dot,
    /// Glass cards over a colour preset's background.
    Liquid,
    /// Flat, like Windows 11's own flyouts, following Windows' light or dark mode.
    Windows,
    /// Frosted glass: Windows blurs the desktop behind a transparent panel (`shell/glass.rs`).
    Glass,
}

/// Background colour preset (Liquid look): one muted hue each. The colours are in `src/shell/liquid.css`.
/// (An old file's `motion` field, from when the background moved, is ignored.)
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Preset {
    Ocean,
    Graphite,
    Forest,
    Plum,
    Ember,
    Rose,
}

/// Accent colour preset (Dot look). The colours are in `src/shell/dot.css`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Accent {
    Red,
    Amber,
    Violet,
    Blue,
    Green,
}

pub struct SettingsState {
    path: PathBuf,
    current: Mutex<Settings>,
}

impl SettingsState {
    pub fn load(app: &AppHandle) -> tauri::Result<Self> {
        let path = app.path().config_dir()?.join("Traywise").join("settings.json");
        Ok(Self { current: Mutex::new(read(&path)), path })
    }

    pub fn get(&self) -> Settings {
        self.current.lock().unwrap().clone()
    }
}

/// No file yet: defaults. A field missing from the file (say, one added in a later version)
/// gets its default, and so does one with a value this version doesn't know (say, a look added in a
/// later one). An unreadable file: defaults for everything. Either way the file is kept as
/// `settings.invalid.json` so the next save doesn't silently destroy it.
fn read(path: &Path) -> Settings {
    let aside = path.with_file_name("settings.invalid.json");
    let text = match read_patiently(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Settings::default(),
        Err(e) => {
            eprintln!("couldn't read {} ({e}); using default settings", path.display());
            let _ = std::fs::rename(path, aside);
            return Settings::default();
        }
    };
    // Lay the file's fields over the defaults (rather than `#[serde(default)]`, which would make
    // every field optional in the generated TypeScript type).
    let merged = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&text).and_then(|mut file| {
        // 0.2 had one board: it becomes page 1.
        if let Some(board) = file.remove("board").filter(|b| b.is_array()) {
            file.entry("pages").or_insert(serde_json::Value::Array(vec![board]));
        }
        // Up to 0.4.0, quiet on disconnect was a switch.
        if file.remove("lowerVolumeOnUnplug") == Some(true.into()) {
            file.entry("onDisconnect").or_insert("quiet".into());
        }
        // A tile's own readings must be exactly two; anything else is dropped (it then uses the default).
        if let Some(pages) = file.get_mut("pages").and_then(|p| p.as_array_mut()) {
            for tile in pages.iter_mut().filter_map(|p| p.as_array_mut()).flatten() {
                if tile.get("readings").is_some_and(|r| serde_json::from_value::<[Reading; 2]>(r.clone()).is_err()) {
                    tile["readings"] = serde_json::Value::Null;
                }
            }
        }
        let serde_json::Value::Object(mut fields) = serde_json::to_value(Settings::default())? else {
            unreachable!("Settings serializes to a JSON object")
        };
        let defaults = fields.clone();
        fields.extend(file);
        serde_json::from_value(serde_json::Value::Object(fields.clone())).or_else(|e| {
            eprintln!("{} has a value this version doesn't know ({e}); using its default", path.display());
            let _ = std::fs::copy(path, &aside);
            let known = keep_known(defaults, fields);
            serde_json::from_value(serde_json::Value::Object(known))
        })
    });
    merged.unwrap_or_else(|e| {
        eprintln!("{} is invalid ({e}); using default settings", path.display());
        let _ = std::fs::rename(path, &aside);
        Settings::default()
    })
}

/// Reads the file, trying for up to a second while something else (a backup, an antivirus) has it locked.
fn read_patiently(path: &Path) -> std::io::Result<String> {
    for _ in 0..5 {
        match std::fs::read_to_string(path) {
            Err(e) if !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => std::thread::sleep(Duration::from_millis(200)),
            result => return result,
        }
    }
    std::fs::read_to_string(path)
}

type Fields = serde_json::Map<String, serde_json::Value>;

/// The defaults with every field of `file` that this version understands. Modules it doesn't know are left
/// out, rather than losing the choice of all the others.
fn keep_known(mut fields: Fields, file: Fields) -> Fields {
    for (name, mut value) in file {
        if name == "enabledModules"
            && let Some(ids) = value.as_array_mut()
        {
            ids.retain(|id| serde_json::from_value::<ModuleId>(id.clone()).is_ok());
        }
        let before = fields.insert(name.clone(), value);
        if serde_json::from_value::<Settings>(serde_json::Value::Object(fields.clone())).is_err()
            && let Some(before) = before
        {
            fields.insert(name, before);
        }
    }
    fields
}

/// Writes through a temporary file, so a crash or a power cut mid-write can't leave a half-written settings.json.
fn write(path: &Path, settings: &Settings) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().expect("settings path has a folder"))?;
    let tmp = path.with_extension("json.tmp");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(serde_json::to_string_pretty(settings)?.as_bytes())?;
    file.sync_all()?; // on the disk before it takes the old file's place
    drop(file);
    std::fs::rename(tmp, path)
}

#[tauri::command]
#[specta::specta]
pub fn get_settings(state: State<SettingsState>) -> Settings {
    state.get()
}

/// Saves the settings, then starts or stops modules to match.
#[tauri::command]
#[specta::specta]
pub fn set_settings(
    app: AppHandle,
    settings: Settings,
    state: State<SettingsState>,
    modules: State<Modules>,
) -> Result<(), String> {
    // Before saving, so new keys another app already uses are refused instead of silently not working.
    // Keys that were already saved are only tried again (the other app may have let go of them):
    // they mustn't stop every other setting from being saved.
    let new_keys = state.current.lock().unwrap().panel_shortcut != settings.panel_shortcut;
    if let Err(e) = crate::shell::panel::set_shortcut(&app, &settings.panel_shortcut)
        && new_keys
    {
        return Err(e);
    }
    let unchanged = *state.current.lock().unwrap() == settings;
    if !unchanged {
        write(&state.path, &settings).map_err(|e| {
            eprintln!("couldn't save settings: {e}");
            "Couldn't save your settings, so the last change was undone."
        })?;
    }
    modules.apply(&settings);
    crate::shell::edge::apply(&app, &settings);
    crate::shell::tray::apply_settings(&app, &settings);
    // Only the look decides the frame. Re-framing resizes the window, which visibly nudges the
    // panel, so don't do it for every other save (like each tile moved on the home board).
    let reframe = {
        let mut current = state.current.lock().unwrap();
        let reframe = current.look != settings.look || current.transparent != settings.transparent || current.glass_clear != settings.glass_clear || current.glass_wallpaper != settings.glass_wallpaper;
        *current = settings;
        reframe
    };
    // After saving: the window's frame and size follow the saved settings.
    if reframe {
        crate::shell::panel::refresh_frame(&app);
    }
    Ok(())
}

/// Whether Traywise starts with Windows. Windows keeps this (in the registry's Run list), not settings.json.
#[tauri::command]
#[specta::specta]
pub fn get_autostart(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| refused("start with Windows", e))
}

#[tauri::command]
#[specta::specta]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let autolaunch = app.autolaunch();
    if enabled { autolaunch.enable() } else { autolaunch.disable() }.map_err(|e| refused("start with Windows", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_valid_and_invalid_files() {
        let dir = std::env::temp_dir().join(format!("traywise-settings-test-{}", std::process::id()));
        let path = dir.join("settings.json");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(read(&path), Settings::default(), "no file yet");

        let custom = Settings {
            enabled_modules: vec![],
            look: Look::Windows,
            transparent: true,
            single_hue: false,
            preset: Preset::Graphite,
            accent: Accent::Blue,
            glass_accent: Accent::Violet,
            glass_clear: true,
            glass_vivid: true,
            glass_wallpaper: GlassWallpaper::Tray,
            title_line: true,
            plain_background: true,
            mic_shortcut: "Ctrl+Shift+F9".into(),
            on_disconnect: OnDisconnect::Pause,
            keep_awake_low_battery: true,
            panel_shortcut: "Ctrl+Shift+F10".into(),
            check_updates: false,
            onboarded: true,
            pages: Some(vec![vec![BoardTile { id: "quick-toggles/dark".into(), w: 2, h: 1, x: 2, y: 0, readings: None }], vec![]]),
            auto_arrange: false,
            monitor_readings: [Reading::Upload, Reading::Cpu],
            edge_open: true,
            edge_handle: true,
            edge_side: EdgeSide::Left,
            edge_handle_accent: true,
            clock_zone: Some("Asia/Tokyo".into()),
            clock_style: ClockStyle::Analogue,
            focus_chime: false,
            last_seen_version: Some("0.3.0".into()),
            focus_style: FocusStyle::Hourglass,
            focus_presets: vec![FocusPreset { focus: 45, rest: 10 }],
            focus_long_rest: 20,
            focus_auto_next: false,
            focus_dnd_focus: false,
            focus_dnd_rest: true,
        };
        write(&path, &custom).unwrap();
        assert_eq!(read(&path), custom, "saved and read back");

        std::fs::write(&path, r#"{ "preset": "graphite" }"#).unwrap();
        assert_eq!(read(&path), Settings { preset: Preset::Graphite, ..Settings::default() }, "missing fields");

        std::fs::write(&path, r#"{ "preset": "forest", "motion": "onOpen" }"#).unwrap();
        assert_eq!(read(&path), Settings { preset: Preset::Forest, ..Settings::default() }, "old field ignored");

        std::fs::write(&path, r#"{ "lowerVolumeOnUnplug": true }"#).unwrap();
        assert_eq!(read(&path), Settings { on_disconnect: OnDisconnect::Quiet, ..Settings::default() }, "0.4.0's switch");

        // A 0.1.0 settings file: every newer setting takes its default, nothing is lost.
        std::fs::write(
            &path,
            r#"{ "enabledModules": ["volume-mixer", "keep-awake", "audio-devices", "system-monitor", "quick-toggles"],
                 "look": "liquid", "transparent": true, "singleHue": false, "preset": "plum",
                 "micShortcut": "Ctrl+Alt+M", "panelShortcut": "Ctrl+Alt+T", "checkUpdates": true, "onboarded": true }"#,
        )
        .unwrap();
        let upgraded = read(&path);
        assert_eq!(
            upgraded,
            Settings {
                enabled_modules: vec![ModuleId::VolumeMixer, ModuleId::KeepAwake, ModuleId::AudioDevices, ModuleId::SystemMonitor, ModuleId::QuickToggles],
                look: Look::Liquid,
                transparent: true,
                single_hue: false,
                preset: Preset::Plum,
                onboarded: true,
                ..Settings::default()
            },
            "0.1.0 file"
        );

        // A tile's own readings that aren't exactly two known ones are dropped, not fatal.
        std::fs::write(
            &path,
            r#"{ "pages": [[{ "id": "system-monitor/monitor", "w": 4, "h": 1, "x": 0, "y": 0, "readings": ["cpu", "memory", "upload"] }]] }"#,
        )
        .unwrap();
        assert_eq!(read(&path).pages.unwrap()[0][0].readings, None, "bad readings");

        // A 0.2 file's single board becomes page 1; a board never changed (null) stays the default.
        std::fs::write(
            &path,
            r#"{ "board": [{ "id": "wifi/wifi", "w": 1, "h": 1, "x": 3, "y": 0 }, { "id": "clock/clock", "w": 2, "h": 1, "x": 0, "y": 1 }] }"#,
        )
        .unwrap();
        assert_eq!(
            read(&path).pages,
            Some(vec![vec![
                BoardTile { id: "wifi/wifi".into(), w: 1, h: 1, x: 3, y: 0, readings: None },
                BoardTile { id: "clock/clock".into(), w: 2, h: 1, x: 0, y: 1, readings: None },
            ]]),
            "0.2 board"
        );
        std::fs::write(&path, r#"{ "board": null }"#).unwrap();
        assert_eq!(read(&path), Settings::default(), "0.2 default board");

        // From a newer version: only what this one doesn't know falls back, and the file is kept aside.
        let newer = r#"{ "look": "hologram", "preset": "plum", "enabledModules": ["wifi", "teleporter", "clock"], "onboarded": true }"#;
        std::fs::write(&path, newer).unwrap();
        assert_eq!(
            read(&path),
            Settings { preset: Preset::Plum, enabled_modules: vec![ModuleId::Wifi, ModuleId::Clock], onboarded: true, ..Settings::default() },
            "newer file"
        );
        assert_eq!(std::fs::read_to_string(dir.join("settings.invalid.json")).unwrap(), newer);

        std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(read(&path), Settings::default(), "not text");
        assert!(!path.exists() && dir.join("settings.invalid.json").exists(), "moved aside, so a save can't overwrite it");

        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(read(&path), Settings::default(), "invalid file");
        assert_eq!(std::fs::read_to_string(dir.join("settings.invalid.json")).unwrap(), "{ not json", "kept aside");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
