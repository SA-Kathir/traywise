//! The tray icon: left-click toggles the panel, middle-click mutes the microphones, right-click opens a menu
//! (Settings, the microphone mute, Keep awake and Focus when those modules run, Quit). While microphones
//! are muted or Keep awake is on, it gets a dot in a corner and a line in its tooltip.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use super::panel;
use crate::modules::keep_awake::Mode;
use crate::modules::{audio_devices, focus, keep_awake};
use crate::settings::{FocusPreset, Settings};
use crate::module::ModuleId;

pub const ID: &str = "main";
const MUTED: [u8; 3] = [0xe5, 0x48, 0x4d]; // the muted badge's red disc, bottom right
const AWAKE: [u8; 3] = [0xff, 0xff, 0xff]; // the Keep awake cup, top right

/// The tray's own image: the small-size variant of the app icon (no glass plate, bolder glyph),
/// which stays legible at tray size. Made from icons/source/app-icon-small.svg.
fn tray_icon() -> Image<'static> {
    Image::from_bytes(include_bytes!("../../icons/tray.png")).expect("icons/tray.png is a valid PNG")
}

/// What the icon shows besides Traywise itself. Modules set their part, and clear it when they stop.
#[derive(Clone, Default, PartialEq)]
struct Status {
    /// Which modules are switched on, so the menu only offers what works.
    mics_available: bool,
    awake_available: bool,
    focus_available: bool,
    /// The lengths the menu offers to start a Focus cycle with.
    focus_presets: Vec<FocusPreset>,
    /// The icon's colour (0xRRGGBB): the look's accent.
    accent: u32,
    mics_muted: bool,
    /// The tooltip line, like "Keeping awake until 3:40 PM". None when Keep awake is off.
    awake: Option<String>,
    /// The mode picked, which can be waiting (for mains, say) while `awake` is None.
    awake_mode: Mode,
    /// The tooltip line for a running Focus cycle, like "Focus until 3:40 PM". None when none is running.
    focus: Option<String>,
    /// Whether the running Focus cycle is paused. None when none is running.
    focus_paused: Option<bool>,
}

/// The icon or tooltip couldn't be drawn (no taskbar yet, or Explorer is restarting), so it shows an old state.
static STALE: AtomicBool = AtomicBool::new(false);

/// Makes the tray icon: at startup, and again if an update took it away and then didn't start.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    app.manage(Mutex::new(Status::default())); // (keeps the one that's there)
    app.manage(Mutex::new(None::<Lines>));
    *app.state::<Mutex<Option<Lines>>>().lock().unwrap() = None;
    TrayIconBuilder::with_id(ID)
        .icon(tray_icon())
        .tooltip("Traywise")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "quit" => app.exit(0),
            "settings" => panel::open_settings(app),
            "mics" => toggle_mics(app),
            "focus-pause" => {
                let paused = app.state::<Mutex<Status>>().lock().unwrap().focus_paused == Some(true);
                focus_control(app, if paused { focus::FocusAction::Resume } else { focus::FocusAction::Pause });
            }
            "focus-skip" => focus_control(app, focus::FocusAction::Skip),
            "focus-end" => focus_control(app, focus::FocusAction::End),
            id => {
                if let Some((_, mode)) = AWAKE_MODES.iter().find(|(label, _)| *label == id) {
                    let _ = keep_awake::keep_awake_set_mode(app.state(), *mode);
                    redraw(app); // Windows unticks a ticked line when it's clicked, even if nothing changes
                } else if let Some(i) = id.strip_prefix("focus-start-").and_then(|i| i.parse::<usize>().ok()) {
                    let preset = app.state::<Mutex<Status>>().lock().unwrap().focus_presets.get(i).copied();
                    if let Some(p) = preset {
                        let _ = focus::focus_start(app.state(), p.focus, p.rest);
                    }
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(event, TrayIconEvent::Enter { .. }) && STALE.load(Ordering::Relaxed) {
                redraw(tray.app_handle());
            }
            if let TrayIconEvent::Click { button, button_state: MouseButtonState::Up, .. } = event {
                match button {
                    MouseButton::Left => panel::toggle(tray.app_handle(), true),
                    MouseButton::Middle => toggle_mics(tray.app_handle()),
                    MouseButton::Right => {} // the menu
                }
            }
        })
        .build(app)?;
    redraw(app);
    Ok(())
}

/// Mutes every microphone, or unmutes them. Does nothing while Audio devices is off.
fn toggle_mics(app: &AppHandle) {
    audio_devices::toggle_mics(app);
    redraw(app); // Windows ticks the line on a click by itself, also when there's no microphone to mute
}

fn focus_control(app: &AppHandle, action: focus::FocusAction) {
    let _ = focus::focus_control(app.state(), action);
}

/// Keep awake's choices in the menu; the label is the item's id too.
const AWAKE_MODES: [(&str, Mode); 4] =
    [("Off", Mode::Off), ("For 30 minutes", Mode::Minutes(30)), ("For 1 hour", Mode::Minutes(60)), ("Until you turn it off", Mode::On)];

/// The right-click menu's lines that change while it's up. The menu itself is only made again when a module
/// is switched on or off or Focus's lengths change: swapping it loses a click made while it's open, and
/// Windows runs out of numbers for the lines after some thousands.
struct Lines {
    /// What the menu was made for.
    made_for: (bool, bool, bool, Vec<FocusPreset>),
    mics: CheckMenuItem<tauri::Wry>,
    awake: Vec<(Mode, CheckMenuItem<tauri::Wry>)>,
    focus_starts: Vec<MenuItem<tauri::Wry>>,
    focus_pause: MenuItem<tauri::Wry>,
    /// Next phase and End.
    focus_running: [MenuItem<tauri::Wry>; 2],
}

impl Lines {
    fn wanted(status: &Status) -> (bool, bool, bool, Vec<FocusPreset>) {
        (status.mics_available, status.awake_available, status.focus_available, status.focus_presets.clone())
    }

    /// The menu, with the lines of a module only while it's on.
    fn make(app: &AppHandle, status: &Status) -> tauri::Result<(Menu<tauri::Wry>, Self)> {
        let item = |id: &str, label: &str| MenuItem::with_id(app, id, label, true, None::<&str>);
        let check = |id: &str, label: &str| CheckMenuItem::with_id(app, id, label, true, false, None::<&str>);
        let starts = status.focus_presets.iter().enumerate();
        let lines = Self {
            made_for: Self::wanted(status),
            mics: check("mics", "Mute microphones")?,
            awake: AWAKE_MODES.iter().map(|(label, mode)| Ok((*mode, check(label, label)?))).collect::<tauri::Result<_>>()?,
            focus_starts: starts.map(|(i, p)| item(&format!("focus-start-{i}"), &format!("Start {}/{}", p.focus, p.rest))).collect::<tauri::Result<_>>()?,
            focus_pause: item("focus-pause", "Pause")?,
            focus_running: [item("focus-skip", "Next phase")?, item("focus-end", "End")?],
        };
        let menu = Menu::new(app)?;
        menu.append(&item("settings", "Settings")?)?;
        if status.mics_available || status.awake_available || status.focus_available {
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        }
        if status.mics_available {
            menu.append(&lines.mics)?;
        }
        if status.awake_available {
            let awake = Submenu::new(app, "Keep awake", true)?;
            for (_, line) in &lines.awake {
                awake.append(line)?;
            }
            menu.append(&awake)?;
        }
        if status.focus_available {
            let focus = Submenu::new(app, "Focus", true)?;
            for line in &lines.focus_starts {
                focus.append(line)?;
            }
            focus.append(&PredefinedMenuItem::separator(app)?)?;
            focus.append(&lines.focus_pause)?;
            for line in &lines.focus_running {
                focus.append(line)?;
            }
            menu.append(&focus)?;
        }
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&item("quit", "Quit Traywise")?)?;
        Ok((menu, lines))
    }

    /// Ticks, greys out and words the lines for the current state.
    fn update(&self, status: &Status) -> tauri::Result<()> {
        self.mics.set_checked(status.mics_muted)?;
        for (mode, line) in &self.awake {
            line.set_checked(*mode == status.awake_mode)?;
        }
        let running = status.focus_paused.is_some();
        for line in &self.focus_starts {
            line.set_enabled(!running)?;
        }
        self.focus_pause.set_text(if status.focus_paused == Some(true) { "Resume" } else { "Pause" })?;
        for line in self.focus_running.iter().chain([&self.focus_pause]) {
            line.set_enabled(running)?;
        }
        Ok(())
    }
}

/// Which of the menu's lines apply: after each settings save, and at startup.
pub fn apply_settings(app: &AppHandle, settings: &Settings) {
    update(app, |status| {
        status.mics_available = settings.enabled_modules.contains(&ModuleId::AudioDevices);
        status.awake_available = settings.enabled_modules.contains(&ModuleId::KeepAwake);
        status.focus_available = settings.enabled_modules.contains(&ModuleId::Focus);
        status.focus_presets = settings.focus_presets.clone();
        status.accent = super::edge::accent_rgb(settings);
    });
}

pub fn set_mics_muted(app: &AppHandle, muted: bool) {
    update(app, |status| status.mics_muted = muted);
}

/// `paused`: whether the running cycle is, or None when none is running.
pub fn set_focus(app: &AppHandle, line: Option<String>, paused: Option<bool>) {
    update(app, |status| (status.focus, status.focus_paused) = (line, paused));
}

pub fn set_keep_awake(app: &AppHandle, mode: Mode, line: Option<String>) {
    update(app, |status| (status.awake_mode, status.awake) = (mode, line));
}

/// Notes a change and has the icon, tooltip and menu redrawn, only when something changed. Called from the
/// modules' threads, which must never wait for the main thread: it may be waiting for them to stop. (Every
/// tray and menu call made on another thread does wait for it.) So the redraw is only queued here. On the
/// main thread itself it happens at once.
fn update(app: &AppHandle, change: impl FnOnce(&mut Status)) {
    let Some(state) = app.try_state::<Mutex<Status>>() else { return };
    {
        let mut status = state.lock().unwrap();
        let before = status.clone();
        change(&mut status);
        if *status == before {
            return;
        }
    }
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || redraw(&app2));
}

/// Draws the status as it is now, not as it was when the redraw was queued, so the last one to run always
/// shows the latest. Main thread only. Works on a copy, so nothing waits for the tray with the lock held.
fn redraw(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(ID) else { return };
    let status = app.state::<Mutex<Status>>().lock().unwrap().clone();
    let state = app.state::<Mutex<Option<Lines>>>();
    let mut lines = state.lock().unwrap();
    if lines.as_ref().is_none_or(|l| l.made_for != Lines::wanted(&status)) {
        match Lines::make(app, &status) {
            Ok((menu, made)) => {
                let _ = tray.set_menu(Some(menu));
                *lines = Some(made);
            }
            Err(e) => eprintln!("tray: couldn't make the menu: {e}"),
        }
    }
    if let Some(lines) = lines.as_ref() {
        let _ = lines.update(&status);
    }
    let mut tooltip = String::from("Traywise");
    if status.mics_muted {
        tooltip += "\nMicrophones muted";
    }
    if let Some(line) = &status.awake {
        tooltip += "\n";
        tooltip += line;
    }
    if let Some(line) = &status.focus {
        tooltip += "
";
        tooltip += line;
    }
    let icon = badged(&tinted(&tray_icon(), status.accent), status.mics_muted, status.awake.is_some());
    let drawn = tray.set_tooltip(Some(tooltip)).and(tray.set_icon(Some(icon)));
    STALE.store(drawn.is_err(), Ordering::Relaxed);
}

/// The icon with its bright tile (the top left one) in `accent` (0xRRGGBB), like the website's logo: each
/// pixel there is mixed between the dark plate's colour and the accent by how light it is. The other three
/// tiles and the plate stay as they are. A zero accent (not set yet) leaves the icon as it is.
fn tinted(icon: &Image, accent: u32) -> Image<'static> {
    const PLATE: [f32; 3] = [11.0, 11.0, 12.0];
    const TILE: f32 = 244.0;
    let (width, height) = (icon.width() as usize, icon.height() as usize);
    let mut rgba = icon.rgba().to_vec();
    if accent != 0 {
        let target = [(accent >> 16 & 0xff) as f32, (accent >> 8 & 0xff) as f32, (accent & 0xff) as f32];
        for y in 0..height / 2 {
            for x in 0..width / 2 {
                let pixel = &mut rgba[(y * width + x) * 4..][..3];
                let light = 0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32;
                let t = ((light - PLATE[1]) / (TILE - PLATE[1])).clamp(0.0, 1.0);
                for c in 0..3 {
                    pixel[c] = (PLATE[c] + (target[c] - PLATE[c]) * t).round() as u8;
                }
            }
        }
    }
    Image::new_owned(rgba, icon.width(), icon.height())
}

/// Distance from (px, py) to the segment a-b.
fn segment(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (px - a.0 - t * dx).hypot(py - a.1 - t * dy)
}

/// Anti-aliased coverage of a pixel at signed distance `d` (negative inside the shape).
fn cover(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// Signed distance to a rounded box with corners (x0, y0)-(x1, y1) and corner radius `rd`.
fn rounded_box(u: f32, v: f32, (x0, y0, x1, y1): (f32, f32, f32, f32), rd: f32) -> f32 {
    let (qx, qy) = ((u - (x0 + x1) / 2.0).abs() - (x1 - x0) / 2.0 + rd, (v - (y0 + y1) / 2.0).abs() - (y1 - y0) / 2.0 + rd);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rd
}

/// Signed distance to a coffee cup (body, handle on the right, two steam strokes), like the Keep awake
/// tile's icon. `r` is the glyph's size and the origin its centre.
fn cup(u: f32, v: f32, r: f32) -> f32 {
    let (u, v) = (u / r, v / r);
    let handle = if u > 0.2 { ((u - 0.3).hypot(v - 0.33) - 0.3).abs() - 0.09 } else { f32::MAX };
    let steam = segment(u, v, (-0.5, -0.62), (-0.5, -0.38)).min(segment(u, v, (-0.1, -0.62), (-0.1, -0.38))) - 0.1;
    rounded_box(u, v, (-0.78, -0.05, 0.32, 0.72), 0.2).min(handle).min(steam) * r
}

/// How much of a white microphone with a slash through it covers (u, v), inside a disc of radius `r`.
fn muted_mic(u: f32, v: f32, r: f32) -> f32 {
    let mic = cover(segment(u, v, (0.0, -0.3 * r), (0.0, 0.2 * r)) - 0.3 * r);
    let slash = segment(u, v, (-0.5 * r, -0.55 * r), (0.5 * r, 0.55 * r));
    // The slash is cut out of the microphone with a thin gap, so the two stay apart at 16 px.
    (mic * (1.0 - cover(slash - 0.16 * r))).max(cover(slash - 0.07 * r))
}

/// Mixes `colour` into the pixel by `amount` and keeps the pixel's alpha at least that opaque.
fn paint(pixel: &mut [u8], colour: [u8; 3], amount: f32) {
    for c in 0..3 {
        pixel[c] = (pixel[c] as f32 + (colour[c] as f32 - pixel[c] as f32) * amount).round() as u8;
    }
    pixel[3] = (pixel[3] as f32 + (255.0 - pixel[3] as f32) * amount).round() as u8;
}

// Badge layout in a 32 x 32 icon's pixels (origin top left), from the maintainers' Figma design; scaled to
// the icon's real width. The cup's ring ends 1.3 px above the microphone's ring, so they never touch.
const MIC: (f32, f32, f32, f32) = (24.2, 24.2, 6.8, 1.5); // centre x, centre y, disc radius, clear ring
const CUP: (f32, f32, f32, f32) = (25.6, 7.4, 8.3, 1.2); // glyph centre x, centre y, size, clear ring

/// The Traywise icon with a badge per state, each cut out with a clear ring so it reads as a mark on
/// Traywise's icon rather than a separate (Windows) mute icon: a red disc with a slashed microphone
/// (bottom right) for muted microphones, and a white coffee cup (top right) for Keep awake, like the
/// Keep awake tile's icon. Drawn from distances to circles and line segments.
fn badged(icon: &Image, muted: bool, awake: bool) -> Image<'static> {
    let (width, height) = (icon.width(), icon.height());
    let mut rgba = icon.rgba().to_vec();
    let scale = width as f32 / 32.0;
    let [(mic_x, mic_y, disc, mic_ring), (cup_x, cup_y, mug, cup_ring)] = [MIC, CUP].map(|(a, b, c, d)| (a * scale, b * scale, c * scale, d * scale));
    for y in 0..height {
        for x in 0..width {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let pixel = &mut rgba[((y * width + x) * 4) as usize..][..4];
            if awake {
                let d = cup(px - cup_x, py - cup_y, mug);
                pixel[3] = (pixel[3] as f32 * (1.0 - cover(d - cup_ring))).round() as u8;
                paint(pixel, AWAKE, cover(d));
            }
            if muted {
                let d = (px - mic_x).hypot(py - mic_y);
                pixel[3] = (pixel[3] as f32 * (1.0 - cover(d - disc - mic_ring))).round() as u8;
                let colour = MUTED.map(|c| c as f32 + (255.0 - c as f32) * muted_mic(px - mic_x, py - mic_y, disc));
                paint(pixel, colour.map(|c| c as u8), cover(d - disc));
            }
        }
    }
    Image::new_owned(rgba, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_top_left_tile_takes_the_accent() {
        // 2 x 2 pixels: the top left is the bright tile, the others a dimmed tile and the plate.
        let icon = Image::new_owned([[244, 244, 242, 255], [104, 104, 104, 255], [104, 104, 104, 255], [11, 11, 12, 255]].concat(), 2, 2);
        let out = tinted(&icon, 0xd9_2b_24);
        assert_eq!(&out.rgba()[..4], [0xd9, 0x2b, 0x24, 255]);
        assert_eq!(&out.rgba()[4..], &icon.rgba()[4..], "the rest is untouched");
        assert_eq!(tinted(&icon, 0).rgba(), icon.rgba(), "no accent yet: unchanged");
    }

    #[test]
    fn badges_sit_in_their_corners_with_a_clear_ring() {
        // A black 64 x 64 icon, so white badge parts show up against it.
        let black = Image::new_owned([0, 0, 0, 255].repeat(64 * 64), 64, 64);
        let pixel = |image: &Image, x: u32, y: u32| image.rgba()[((y * 64 + x) * 4) as usize..][..4].to_vec();
        let (red, white, black_px) = ([MUTED[0], MUTED[1], MUTED[2], 255], [255; 4], [0, 0, 0, 255]);
        let both = badged(&black, true, true);
        assert_eq!(pixel(&both, 55, 48), red, "red disc, bottom right");
        assert_eq!(pixel(&both, 47, 42), white, "the microphone is white");
        assert_eq!(pixel(&both, 51, 22), white, "the cup's body, top right");
        assert_eq!(pixel(&both, 48, 32)[3], 0, "ring above the disc is see-through");
        assert_eq!(pixel(&both, 51, 30), black_px, "the two rings leave a gap of plate between them");
        assert_eq!(pixel(&both, 10, 10), black_px, "the icon itself is untouched");
        let muted = badged(&black, true, false);
        assert_eq!(pixel(&muted, 55, 48), red);
        assert_eq!(pixel(&muted, 51, 22), black_px, "no cup when Keep awake is off");
        let awake = badged(&black, false, true);
        assert_eq!(pixel(&awake, 51, 22), white);
        assert_eq!(pixel(&awake, 51, 28)[3], 0, "ring below the cup is see-through");
        assert_eq!(pixel(&awake, 55, 48), black_px, "no disc when mics are live");
        assert_eq!(badged(&black, false, false).rgba(), black.rgba(), "no badges: unchanged");
    }
}
