//! The panel: one borderless, always-on-top window that the tray icon shows and hides.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use tauri_specta::Event;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDC, GetDIBits, HALFTONE, ReleaseDC, SRCCOPY, SelectObject, SetStretchBltMode, StretchBlt,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, WS_CAPTION, IsIconic, IsWindowVisible, SPI_GETCLIENTAREAANIMATION, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetWindowPos, ShowWindow, SystemParametersInfoW,
};
use windows::core::BOOL;

use super::glass::{self, Glass};
use super::webview;
use crate::module::Modules;
use crate::settings::{EdgeSide, GlassWallpaper, Look, Settings, SettingsState};

pub(super) const LABEL: &str = "panel";
/// A tray click right after the panel lost focus is the same click that closed it, so ignore it.
const REOPEN_GUARD: Duration = Duration::from_millis(250);
/// How long after a frame change the focus loss Windows reports is ignored.
const REFRAME_GUARD: Duration = Duration::from_millis(400);
/// Panel size in logical pixels. The height is fixed, so nothing moves when switching pages; what
/// doesn't fit scrolls.
const WIDTH: f64 = 360.0;
const HEIGHT: f64 = 648.0;

#[derive(Default)]
pub struct PanelState {
    /// When the panel was last hidden, for the reopen guard.
    last_hidden: Mutex<Option<Instant>>,
    /// When the panel was last asked to show, for timing how long it takes to appear.
    shown_at: Mutex<Option<Instant>>,
    /// The registered open/close shortcut.
    shortcut: Mutex<Option<String>>,
    /// Opened by resting the mouse on the screen's edge (not the tray or the shortcut): it sits at
    /// the right, centred, doesn't take the keyboard, and closes when the mouse leaves.
    hover: AtomicBool,
    /// An edge-opened panel is sliding out: a second close request waits for it.
    closing: AtomicBool,
    /// When the frame was last changed: Windows reports the focus lost a moment later (after the change
    /// has returned), which isn't a click elsewhere.
    reframed_at: Mutex<Option<Instant>>,
    /// Counts open/close animations: an animation stops when a newer one has started.
    anim: AtomicU32,
    /// While the page waits to come in: the UI says (`panel_ready`) once its tiles have their data.
    ready: Mutex<Option<std::sync::mpsc::Sender<()>>>,
    /// The Glass look's blur, while that look is on.
    glass: Mutex<Option<Glass>>,
    /// How plain it was behind the panel as it opened, 0 to 100 (`Behind::plain`).
    plain: AtomicU8,
}

pub fn create(app: &tauri::App) -> tauri::Result<()> {
    app.manage(PanelState::default());
    let win = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::default())
        .title("Traywise")
        .inner_size(WIDTH, HEIGHT)
        .visible(false)
        .decorations(false)
        .transparent(true)
        // Same setup the spike's numbers were measured with.
        .no_redirection_bitmap(true)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        // Set per look by `frame`.
        .shadow(false)
        .build()?;
    frame(&win, framed(&app.state::<SettingsState>().get()));
    sync_glass(&win);
    // Windows fades a window in and out when it's shown or hidden: that fade would play on the empty
    // frame around the tiny bar (it lingered for about half a second after closing). The panel
    // animates itself.
    if let Ok(hwnd) = win.hwnd() {
        let off = BOOL(1);
        let _ = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, &off as *const _ as *const c_void, size_of_val(&off) as u32) };
    }
    webview::set_active(&win, false);

    let handle = win.clone();
    win.on_window_event(move |event| match event {
        // Clicking anywhere else closes the panel, like the Windows volume and network flyouts.
        WindowEvent::Focused(false) if is_open(&handle) => {
            if !just_reframed(&handle) {
                hide(&handle);
            }
        }
        // Alt+F4 hides instead of quitting; quit from the tray menu.
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide(&handle);
        }
        _ => {}
    });
    Ok(())
}

pub fn toggle(app: &AppHandle) {
    let Some(win) = app.get_webview_window(LABEL) else { return };
    let just_hidden = app
        .state::<PanelState>()
        .last_hidden
        .lock()
        .unwrap()
        .is_some_and(|t| t.elapsed() < REOPEN_GUARD);
    if is_open(&win) {
        hide(&win);
    } else if !just_hidden {
        app.state::<PanelState>().hover.store(false, Ordering::Relaxed);
        show(&win);
    }
}

/// The mouse rested on the screen's edge (`shell::edge`): open the panel there, if it's closed.
pub fn hover_open(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL)
        && !is_open(&win)
    {
        app.state::<PanelState>().hover.store(true, Ordering::Relaxed);
        show(&win);
    }
}

/// The UI closes an edge-opened panel when the mouse has left it (and it wasn't clicked into).
/// Not while the pointer is beside it, between the panel and the screen's edge (still on the edge
/// it was opened from, say): false then, and the UI asks again a moment later.
#[tauri::command]
#[specta::specta]
pub fn hide_panel(app: AppHandle) -> bool {
    let Some(win) = app.get_webview_window(LABEL) else { return true };
    if just_reframed(&win) {
        return false;
    }
    let mut pointer = POINT::default();
    let mut r = RECT::default();
    if let Ok(hwnd) = win.hwnd()
        && unsafe { GetCursorPos(&mut pointer).is_ok() && GetWindowRect(hwnd, &mut r).is_ok() }
        && beside(&r, pointer, app.state::<SettingsState>().get().edge_side)
    {
        return false;
    }
    hide(&win);
    true
}

/// Esc: closes the panel whatever the pointer is doing (unlike `hide_panel`, which keeps an edge-opened panel
/// while the pointer is still on the edge).
#[tauri::command]
#[specta::specta]
pub fn close_panel(app: AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        hide(&win);
    }
}

/// Over the panel or between it and the screen's edge it opened from, level with it.
fn beside(panel: &RECT, p: POINT, side: EdgeSide) -> bool {
    let across = if side == EdgeSide::Left { p.x <= panel.right } else { p.x >= panel.left };
    across && p.y >= panel.top && p.y < panel.bottom
}

/// Registers the shortcut that opens or closes the panel, replacing the previous one. Fails (keeping
/// the previous one) if Windows or another app already uses those keys.
pub fn set_shortcut(app: &AppHandle, keys: &str) -> Result<(), String> {
    let state = app.state::<PanelState>();
    let mut current = state.shortcut.lock().unwrap();
    if current.as_deref() == Some(keys) {
        return Ok(());
    }
    app.global_shortcut()
        .on_shortcut(keys, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                toggle(app);
            }
        })
        .map_err(|e| {
            eprintln!("couldn't use {keys} to open Traywise: {e}");
            format!("{keys} is already used by another app: pick other keys.")
        })?;
    if let Some(old) = current.replace(keys.to_owned()) {
        let _ = app.global_shortcut().unregister(old.as_str());
    }
    Ok(())
}

/// Whether the open/close shortcut works. False when another app had it already when Traywise started.
#[tauri::command]
#[specta::specta]
pub fn panel_shortcut_works(state: State<PanelState>) -> bool {
    state.shortcut.lock().unwrap().is_some()
}

/// The UI asks for this on the very first start, once setup is drawn.
#[tauri::command]
#[specta::specta]
pub fn open_panel(app: AppHandle) {
    open(&app);
}

/// Opens the panel if it isn't already open. Used when Traywise is launched a second time.
pub fn open(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL)
        && !is_open(&win)
    {
        app.state::<PanelState>().hover.store(false, Ordering::Relaxed);
        show(&win);
    }
}

/// Opens the panel on its Settings page (the tray menu's Settings line).
pub fn open_settings(app: &AppHandle) {
    open(app);
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = ShowSettings {}.emit(&win);
    }
}

/// Sent to the UI to go to its Settings page.
#[derive(Clone, serde::Serialize, specta::Type, tauri_specta::Event)]
pub struct ShowSettings {}

/// Shown and not minimised (a minimised window still counts as visible to Windows). Asked of
/// Windows itself: the edge shows the panel with ShowWindow, which Tauri doesn't track.
fn is_open(win: &WebviewWindow) -> bool {
    win.hwnd().is_ok_and(|h| unsafe { IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() })
}

fn show(win: &WebviewWindow) {
    win.state::<PanelState>().closing.store(false, Ordering::Relaxed);
    *win.state::<PanelState>().shown_at.lock().unwrap() = Some(Instant::now());
    webview::set_active(win, true);
    let hover = win.state::<PanelState>().hover.load(Ordering::Relaxed);
    place(win, hover);
    // Before showing it, so the sample is of what's behind the panel, not the panel.
    let settings = win.state::<SettingsState>().get();
    let sampled = settings.look == Look::Glass;
    let behind = if sampled { win.hwnd().ok().and_then(sample_behind) } else { None };
    win.state::<PanelState>().plain.store(behind.map_or(0, |b| b.plain), Ordering::Relaxed);
    sync_glass(win);
    // For how dark the tint has to be (glass.css). Where the wallpaper covers what is behind, that is unknown: medium.
    let live = win.state::<PanelState>().glass.lock().unwrap().as_ref().is_some_and(Glass::live);
    let covered = if live { wallpaper_strength(win, &settings) } else { 0.0 };
    let backdrop = behind.map(|b| (f32::from(b.brightness) * (1.0 - covered) + 50.0 * covered).round() as u8);
    if hover {
        // Shown without taking the keyboard, so typing elsewhere carries on; a click gives it focus.
        // (SW_SHOWNOACTIVATE also un-minimises.)
        if let Ok(hwnd) = win.hwnd() {
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        }
    } else {
        if win.is_minimized().unwrap_or(false) {
            let _ = win.unminimize();
        }
        let _ = win.show();
        let _ = win.set_focus();
    }
    // The page's tiles come in one after another (shell/island.css). Until now the page has been
    // waiting with nothing showing; once they're all in, it goes back to normal.
    let id = win.state::<PanelState>().anim.fetch_add(1, Ordering::Relaxed) + 1;
    if animations_on() {
        // The page keeps waiting ("pre") until its tiles have their data, so it never comes in half
        // built, but not longer than HOLD_MS (a tile that never answers mustn't keep it blank).
        let (tx, rx) = std::sync::mpsc::channel();
        *win.state::<PanelState>().ready.lock().unwrap() = Some(tx);
        let w = win.clone();
        std::thread::spawn(move || {
            let _ = rx.recv_timeout(HOLD_MS);
            if w.state::<PanelState>().anim.load(Ordering::Relaxed) != id {
                return;
            }
            page_state(&w, Some("in"));
            std::thread::sleep(IN_MS);
            if w.state::<PanelState>().anim.load(Ordering::Relaxed) == id {
                page_state(&w, None);
            }
        });
    } else {
        page_state(win, None);
    }
    win.state::<Modules>().panel_visible(true);
    let no_blur = crate::modules::power::saver_at_start();
    let _ = PanelShown { backdrop, hover, no_blur }.emit(win);
}

/// Sent to the UI each time the panel opens.
#[derive(Clone, serde::Serialize, specta::Type, tauri_specta::Event)]
pub struct PanelShown {
    /// For a transparent look, how bright the screen behind it is (0 black to 100 white), so the
    /// glass can be more solid over dark things.
    pub backdrop: Option<u8>,
    /// Opened from the screen's edge: the UI closes it when the mouse leaves.
    pub hover: bool,
    /// The Glass look has no blur to show (see `PanelState::no_blur`).
    pub no_blur: bool,
}

/// What the screen is like where the panel will appear.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Behind {
    /// 0 black to 100 white.
    brightness: u8,
    /// 0 colourful or varied, 100 plain.
    plain: u8,
}

/// Windows shrinks the area where the panel will appear to an 8 × 8 sample, which becomes two numbers and is then
/// deleted. Nothing is kept or sent anywhere.
/// (The owner allowed this for see-through looks only, and it's only done for the one that uses it; see CLAUDE.md.)
fn sample_behind(hwnd: HWND) -> Option<Behind> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r) }.ok()?;
    let mut pixels = [0u8; 8 * 8 * 4];
    let copied = unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, 8, 8);
        let old = SelectObject(memory, bitmap.into());
        SetStretchBltMode(memory, HALFTONE);
        let drawn = StretchBlt(memory, 0, 0, 8, 8, Some(screen), r.left, r.top, r.right - r.left, r.bottom - r.top, SRCCOPY).as_bool();
        SelectObject(memory, old);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 8,
                biHeight: -8,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = GetDIBits(memory, bitmap, 0, 8, Some(pixels.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        drawn && lines == 8
    };
    copied.then(|| Behind { brightness: brightness(&pixels), plain: plain(&pixels) })
}

/// The average perceived brightness of BGRA pixels, 0 to 100.
fn brightness(bgra: &[u8]) -> u8 {
    let n = (bgra.len() / 4).max(1) as f64;
    let sum: f64 = bgra.as_chunks::<4>().0.iter().map(|p| 0.0722 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.2126 * f64::from(p[2])).sum();
    (sum / n / 255.0 * 100.0).round() as u8
}

/// How plain BGRA pixels are, 0 to 100, from how far they are from their average colour (as a share of full brightness):
/// plain up to 4 %, not at all from 10 %.
fn plain(bgra: &[u8]) -> u8 {
    let pixels = bgra.as_chunks::<4>().0;
    let n = pixels.len().max(1) as f64;
    let spread = (0..3)
        .map(|c| {
            let mean = pixels.iter().map(|p| f64::from(p[c])).sum::<f64>() / n;
            (pixels.iter().map(|p| (f64::from(p[c]) - mean).powi(2)).sum::<f64>() / n).sqrt()
        })
        .fold(0.0, f64::max);
    ((0.10 - spread / 255.0) / 0.06 * 100.0).clamp(0.0, 100.0).round() as u8
}

/// How much of the glass's picture the wallpaper covers, 0 to 1.
fn wallpaper_strength(win: &WebviewWindow, settings: &Settings) -> f32 {
    match settings.glass_wallpaper {
        GlassWallpaper::Tiles => f32::from(win.state::<PanelState>().plain.load(Ordering::Relaxed)) / 100.0,
        GlassWallpaper::Tray => 1.0,
        GlassWallpaper::Off => 0.0,
    }
}

fn hide(win: &WebviewWindow) {
    let state = win.state::<PanelState>();
    // The tiles blur away first (shell/island.css).
    if is_open(win) && animations_on() {
        if state.closing.swap(true, Ordering::Relaxed) {
            return; // already closing
        }
        *state.last_hidden.lock().unwrap() = Some(Instant::now());
        let id = state.anim.fetch_add(1, Ordering::Relaxed) + 1;
        page_state(win, Some("out"));
        let w = win.clone();
        std::thread::spawn(move || {
            std::thread::sleep(OUT_MS);
            if w.state::<PanelState>().anim.load(Ordering::Relaxed) == id {
                let w2 = w.clone();
                let _ = w.run_on_main_thread(move || hide_now(&w2));
            }
        });
        return;
    }
    hide_now(win);
}

fn hide_now(win: &WebviewWindow) {
    win.state::<PanelState>().closing.store(false, Ordering::Relaxed);
    win.state::<PanelState>().anim.fetch_add(1, Ordering::Relaxed);
    // Both: Tauri's hide does nothing when it didn't do the showing (the edge uses ShowWindow).
    let _ = win.hide();
    if let Ok(hwnd) = win.hwnd() {
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
    }
    // Ready for the next open: the page waits with nothing showing ("pre"), because a message sent as
    // the panel shows can reach the page a few frames late, and the tiles would flash first.
    page_state(win, animations_on().then_some("pre"));
    webview::set_active(win, false);
    win.state::<Modules>().panel_visible(false);
    *win.state::<PanelState>().last_hidden.lock().unwrap() = Some(Instant::now());
    crate::updater::check(win.app_handle());
    restart_for_blur(win);
}

/// The blur is lost for the whole run when Energy saver was on at launch. When it has since been
/// switched off, restart (the panel has just closed) to get the blur back, unless a Focus cycle or
/// Keep awake is running, which a restart would end.
fn restart_for_blur(win: &WebviewWindow) {
    let app = win.app_handle();
    if crate::modules::power::saver_at_start()
        && win.state::<SettingsState>().get().look == Look::Glass
        && crate::modules::power::energy_saver_state() == Some(false)
        && !crate::modules::focus::running(app)
        && !crate::modules::keep_awake::running(app)
    {
        app.request_restart(); // (`restart` here would start the new copy while this one still counts as running)
    }
}

/// How long the tiles take to come in (the last one starts about 0.5 s in), and to blur away.
/// Shell/island.css has the same numbers.
const IN_MS: Duration = Duration::from_millis(1000);
const OUT_MS: Duration = Duration::from_millis(390);
/// The longest the page waits for its tiles' data before coming in anyway.
const HOLD_MS: Duration = Duration::from_millis(400);

/// Sets which part of the open/close animation the page is in (`html[data-island]`: "pre", "in" or
/// "out"), or none.
fn page_state(win: &WebviewWindow, state: Option<&str>) {
    let _ = match state {
        Some(s) => win.eval(format!("document.documentElement.dataset.island='{s}'")),
        None => win.eval("delete document.documentElement.dataset.island"),
    };
}

/// Windows' "Animation effects" setting (Accessibility › Visual effects): off means no slide.
fn animations_on() -> bool {
    let mut on = BOOL(1);
    let _ = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut BOOL as *mut c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
    };
    on.as_bool()
}

/// The panel's Quit button, the same as the tray menu's.
#[tauri::command]
#[specta::specta]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

/// Called by the UI when every tile on the page has its data, so the tiles can come in.
#[tauri::command]
#[specta::specta]
pub fn panel_ready(state: State<PanelState>) {
    if let Some(tx) = state.ready.lock().unwrap().take() {
        let _ = tx.send(());
    }
}

/// The mouse has landed on the screen's edge (`shell::edge`) and the panel may open in a moment: wake the
/// modules and the page now, so their data is there by the time it does. `on: false` undoes it if the
/// mouse left without the panel opening.
pub fn warm_up(app: &AppHandle, on: bool) {
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = app2.get_webview_window(LABEL)
            && !is_open(&win)
        {
            webview::set_active(&win, on);
            win.state::<Modules>().panel_visible(on);
        }
    });
}

/// Called by the UI once it has drawn after `panel-shown`. Prints the click-to-drawn time,
/// visible when traywise.exe is started from a terminal.
#[tauri::command]
#[specta::specta]
pub fn panel_painted(state: State<PanelState>) {
    if let Some(shown_at) = state.shown_at.lock().unwrap().take() {
        println!("panel opened in {:.1} ms", shown_at.elapsed().as_secs_f64() * 1000.0);
    }
}

/// Measurement builds only: opens and closes the panel 10 times on its own, so open time and
/// memory after real use can be measured without clicking the tray.
#[cfg(feature = "autotest")]
pub fn autotest(app: AppHandle) {
    std::thread::spawn(move || {
        let Some(win) = app.get_webview_window(LABEL) else { return };
        std::thread::sleep(Duration::from_secs(3));
        for _ in 0..10 {
            show(&win);
            std::thread::sleep(Duration::from_millis(400));
            hide(&win);
            std::thread::sleep(Duration::from_millis(200));
        }
    });
}

/// Which monitor holds the point (x, y), from each monitor's (left, top, width, height) in physical pixels.
fn monitor_at(monitors: &[(i32, i32, u32, u32)], x: i32, y: i32) -> Option<usize> {
    monitors.iter().position(|&(l, t, w, h)| x >= l && x < l + w as i32 && y >= t && y < t + h as i32)
}

/// Sizes the panel (shorter if the screen is) and puts it in the bottom-right corner of the work area
/// (above the taskbar) of the monitor the mouse is on, 12 px margin; opened from the edge, at the
/// edge it was opened from, centred. (The tray icon, the shortcut and the edge are all used with
/// the mouse or just after it, so "the monitor under the mouse" is the one you are looking at.)
fn place(win: &WebviewWindow, edge: bool) {
    let monitors = win.available_monitors().unwrap_or_default();
    let rects: Vec<_> = monitors.iter().map(|m| (m.position().x, m.position().y, m.size().width, m.size().height)).collect();
    let under = win.cursor_position().ok().and_then(|p| monitor_at(&rects, p.x as i32, p.y as i32)).map(|i| monitors[i].clone());
    let (Some(monitor), Ok(hwnd)) = (under.or(win.primary_monitor().ok().flatten()), win.hwnd()) else { return };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let margin = (12.0 * scale) as i32;
    let max_height = area.size.height as i32 - 2 * margin;
    // Glass: the window is bigger than the panel by a clear margin all round, where the panel's shadow
    // falls; the panel itself stays where it always was.
    let pad = if win.state::<SettingsState>().get().look == Look::Glass { (GLASS_PAD * scale).round() as i32 } else { 0 };
    let set = |width: i32, height: i32| {
        let height = height.min(max_height);
        // An edge-opened panel sits at the edge it opened from.
        let x = if edge && win.state::<SettingsState>().get().edge_side == EdgeSide::Left {
            area.position.x + margin
        } else {
            area.position.x + area.size.width as i32 - width - margin
        };
        let y = if edge {
            area.position.y + (area.size.height as i32 - height) / 2
        } else {
            area.position.y + area.size.height as i32 - height - margin
        };
        let _ = unsafe { SetWindowPos(hwnd, None, x - pad, y - pad, width + 2 * pad, height + 2 * pad, SWP_NOZORDER | SWP_NOACTIVATE) };
    };
    let (width, height) = ((WIDTH * scale).round() as i32, (HEIGHT * scale).ceil() as i32);
    set(width, height);
    // Moving to a monitor with another scale makes Windows resize the window for it (from the old
    // size, so it comes out wrong) as the move happens: size it once more, now that it is there.
    // Always, since by now the window already reports the new scale and the move can't be told apart.
    set(width, height);
    // A framed window's shadow takes a few pixels of it: add them back, so the page gets
    // WIDTH x HEIGHT either way. Unframed, there's nothing to add (and Windows briefly misreports
    // a frame right after resizing, so don't measure there).
    if framed(&win.state::<SettingsState>().get()) && let Ok(inner) = win.inner_size() {
        let (frame_w, frame_h) = (width - inner.width as i32, height.min(max_height) - inner.height as i32);
        if frame_w != 0 || frame_h != 0 {
            set(width + frame_w, height + frame_h);
        }
    }
}

/// Called after Settings are saved: the look or background may have changed.
pub fn refresh_frame(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        let state = app.state::<PanelState>();
        // Changing the frame makes Windows drop the focus, which would hide the panel: the focus-loss
        // handler ignores it for a moment (`just_reframed`), then we take the focus back (an
        // edge-opened panel only had it if the user had clicked in; without it, clicking elsewhere
        // wouldn't close the panel any more).
        *state.reframed_at.lock().unwrap() = Some(Instant::now());
        let was_open = is_open(&win);
        let had_focus = win.is_focused().unwrap_or(false) || win.hwnd().is_ok_and(|h| unsafe { GetForegroundWindow() } == h);
        frame(&win, framed(&app.state::<SettingsState>().get()));
        place(&win, state.hover.load(Ordering::Relaxed));
        sync_glass(&win);
        // Tauri's frame change hides a window it didn't show itself (the edge shows it with
        // ShowWindow, so Tauri thinks it's hidden): show it again, still without taking the keyboard.
        if was_open && !is_open(&win) && let Ok(hwnd) = win.hwnd() {
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        }
        if is_open(&win) && (had_focus || !state.hover.load(Ordering::Relaxed)) {
            let _ = win.set_focus();
            // The page inside needs it too, or clicking elsewhere may not register as leaving.
            let _ = tauri::Webview::set_focus(win.as_ref());
        }
        *state.reframed_at.lock().unwrap() = Some(Instant::now());
    }
}

fn just_reframed(win: &WebviewWindow) -> bool {
    win.state::<PanelState>().reframed_at.lock().unwrap().is_some_and(|t| t.elapsed() < REFRAME_GUARD)
}

/// A piece of glass in the page's pixels: a tile, a card or a bar.
#[derive(Clone, Copy, serde::Deserialize, specta::Type)]
pub struct ShapeRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    radius: f64,
    opacity: f64,
    /// How much is scrolled out of sight at the left, top, right and bottom.
    cut: [f64; 4],
    /// How far a press has lifted it, 0 to 1.
    lift: f64,
    /// Not a piece of glass but the tray behind them all.
    tray: bool,
}

/// Every tile, card and bar of the Glass look is a piece of glass of its own: the page says where they are
/// (and again whenever they move), an empty list removes them.
#[tauri::command]
#[specta::specta]
pub fn glass_shapes(app: AppHandle, shapes: Vec<ShapeRect>) {
    let Some(win) = app.get_webview_window(LABEL) else { return };
    let w = win.clone();
    let _ = win.run_on_main_thread(move || {
        let state = w.state::<PanelState>();
        let mut glass = state.glass.lock().unwrap();
        let Some(g) = glass.as_mut() else {
            eprintln!("glass shapes: no blur made yet");
            return;
        };
        let scale = w.scale_factor().unwrap_or(1.0) as f32;
        let (tray, pieces): (Vec<ShapeRect>, Vec<ShapeRect>) = shapes.into_iter().partition(|s| s.tray);
        let physical = |list: Vec<ShapeRect>| -> Vec<glass::Shape> {
            list.iter()
            .map(|s| glass::Shape {
                x: s.x as f32 * scale,
                y: s.y as f32 * scale,
                width: s.width as f32 * scale,
                height: s.height as f32 * scale,
                radius: s.radius as f32 * scale,
                opacity: s.opacity as f32,
                cut: s.cut.map(|c| c as f32 * scale),
                lift: s.lift as f32,
            })
            .collect()
        };
        if let Err(e) = g.set_tray(physical(tray).pop()).and_then(|()| g.set_shapes(&physical(pieces), scale)) {
            eprintln!("glass shapes failed: {e}");
        }
    });
}

/// Whether the window gets Windows 11's frame: every look except transparent Dot, whose cards
/// float over the desktop, where a frame would outline empty space, and Glass, which draws its own
/// rim over the blur. (Only Dot can be transparent; an old Tint file may still say so.)
fn framed(settings: &Settings) -> bool {
    match settings.look {
        Look::Dot => !settings.transparent,
        Look::Glass => false,
        _ => true,
    }
}

/// Glass look: the clear margin round the panel, in logical pixels, for the tiles' shadows
/// (`html.look-glass body` in glass.css has the same number).
const GLASS_PAD: f64 = 16.0;

/// The Glass look's glass exists while that look is on. It has to be made on
/// the thread that owns the window, hence the main thread.
fn sync_glass(win: &WebviewWindow) {
    let w = win.clone();
    let _ = win.run_on_main_thread(move || {
        let state = w.state::<PanelState>();
        let mut glass = state.glass.lock().unwrap();
        let settings = w.state::<SettingsState>().get();
        if settings.look != Look::Glass {
            if let Some(g) = glass.as_mut() {
                let _ = g.hide(); // kept, for when Glass is picked again
            }
            return;
        }
        let (Ok(hwnd), Ok(scale)) = (w.hwnd(), w.scale_factor()) else { return };
        let mut window = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut window) }.is_err() {
            return;
        }
        // The live picture of the desktop comes from functions Windows doesn't document (shell/desktop.rs). If they
        // ever crash the app, the note left here is still there at the next start, which then does without them.
        let first = glass.is_none();
        let trial = w.path().config_dir().ok().map(|d| d.join("Traywise").join("glass.trial"));
        if first {
            let note = env!("CARGO_PKG_VERSION");
            let crashed = trial.as_ref().and_then(|t| std::fs::read_to_string(t).ok()).is_some_and(|t| t == note);
            if !crashed && let Some(t) = &trial {
                let _ = std::fs::write(t, note);
            }
            match Glass::attach(hwnd, !crashed) {
                Ok(g) => *glass = Some(g),
                Err(e) => eprintln!("glass failed: {e}"),
            }
            if crashed {
                eprintln!("the live desktop crashed last time: using Windows' blur this time");
            }
        }
        if let Some(g) = glass.as_mut()
            && let Err(e) = g.set_window(window, scale as f32, settings.glass_clear, wallpaper_strength(&w, &settings))
        {
            eprintln!("glass panel failed: {e}");
        }
        if first && let Some(t) = &trial {
            let _ = std::fs::remove_file(t); // still here: no crash
        }
    });
}

/// Windows 11's rounded corners, 1 px border and drop shadow, like Windows' own flyouts, or none
/// of them (rounded corners alone bring the system shadow and border, so they go together).
fn frame(win: &WebviewWindow, framed: bool) {
    let _ = win.set_shadow(framed);
    let Ok(hwnd) = win.hwnd() else { return };
    if !framed {
        // Windows draws a title bar for any window with this style bit, and the window library can leave
        // it set on a borderless window (it was seen on a cold start with the Glass look).
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(WS_CAPTION.0 as isize));
            let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }
    let corners = if framed { DWMWCP_ROUND } else { DWMWCP_DONOTROUND };
    let color = if framed { DWMWA_COLOR_DEFAULT } else { DWMWA_COLOR_NONE };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corners as *const _ as *const c_void,
            size_of_val(&corners) as u32,
        );
        let _ =
            DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &color as *const _ as *const c_void, size_of_val(&color) as u32);
    }
}


#[cfg(test)]
mod tests {
    #[test]
    fn beside_the_panel() {
        use windows::Win32::Foundation::{POINT, RECT};
        let panel = RECT { left: 1455, top: 227, right: 1905, bottom: 1027 };
        use crate::settings::EdgeSide;
        let at = |x, y| super::beside(&panel, POINT { x, y }, EdgeSide::Right);
        assert!(at(1919, 600), "on the screen's edge, level with it");
        assert!(at(1600, 600), "over it");
        assert!(!at(1400, 600), "to its left");
        assert!(!at(1919, 100), "on the edge, above it");
        let at_left = |x, y| super::beside(&panel, POINT { x, y }, EdgeSide::Left);
        assert!(at_left(0, 600), "on the left edge, level with it");
        assert!(at_left(1600, 600), "over it");
        assert!(!at_left(1919, 600), "to its right"); 
    }

    #[test]
    fn the_monitor_under_a_point() {
        // A laptop screen at the origin, a monitor to its right, and one above the first.
        let monitors = [(0, 0, 1920, 1080), (1920, 0, 2560, 1440), (0, -1080, 1920, 1080)];
        assert_eq!(super::monitor_at(&monitors, 100, 100), Some(0));
        assert_eq!(super::monitor_at(&monitors, 1919, 1079), Some(0), "the last pixel of the first");
        assert_eq!(super::monitor_at(&monitors, 1920, 0), Some(1), "the first pixel of the second");
        assert_eq!(super::monitor_at(&monitors, 3000, 1439), Some(1));
        assert_eq!(super::monitor_at(&monitors, 10, -1), Some(2), "above the origin");
        assert_eq!(super::monitor_at(&monitors, 1920, 1440), None, "outside them all");
        assert_eq!(super::monitor_at(&[], 0, 0), None);
    }

    #[test]
    fn brightness() {
        assert_eq!(super::brightness(&[0, 0, 0, 255].repeat(64)), 0);
        assert_eq!(super::brightness(&[255, 255, 255, 255].repeat(64)), 100);
        assert_eq!(super::brightness(&[0, 255, 0, 255, 0, 0, 0, 255].repeat(32)), 36); // half bright green
    }

    #[test]
    fn plain() {
        assert_eq!(super::plain(&[0, 0, 0, 255].repeat(64)), 100, "a black window");
        assert_eq!(super::plain(&[250, 250, 250, 255, 238, 238, 238, 255].repeat(32)), 100, "a page of text");
        assert_eq!(super::plain(&[0, 0, 200, 255, 200, 0, 0, 255].repeat(32)), 0, "colours as bright as each other");
        assert_eq!(super::plain(&[]), 100);
    }
}

