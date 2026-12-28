//! Throwaway test: can a tile show Windows' system tray icons and pass clicks on to them?
//!
//! Apps add a tray icon by sending a message to the taskbar, which Windows finds by its window class,
//! "Shell_TrayWnd". This opens a hidden window of that class above the taskbar, so the messages come here
//! first. Each one is noted and passed straight on to the real taskbar, which carries on as normal.
//! Nothing is injected into any app, nothing is saved, and closing the window puts everything back.
//!
//! `tray-spike` waits for apps to change their icons. `tray-spike --ask` also asks every app to add its
//! icon again (the "TaskbarCreated" message Explorer sends when it restarts).

use std::cell::RefCell;
use std::time::Instant;

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, PWSTR, w};

const TRAY: PCWSTR = w!("Shell_TrayWnd");
const MAGIC: u32 = 0x3475_3423;
// What Shell_NotifyIcon asks for, and which fields it filled in.
const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIM_SETVERSION: u32 = 4;
const NIF_MESSAGE: u32 = 1;
const NIF_ICON: u32 = 2;
const NIF_TIP: u32 = 4;
const NIF_STATE: u32 = 8;
const NIF_GUID: u32 = 32;
const NIS_HIDDEN: u32 = 1;
/// One cell of the grid, in pixels.
const CELL: i32 = 44;
const COLUMNS: i32 = 8;
const TOP_TIMER: usize = 1;

#[derive(Clone, Debug, PartialEq)]
struct Icon {
    app: isize,
    id: u32,
    guid: Option<[u8; 16]>,
    callback: u32,
    version: u32,
    image: isize,
    tip: String,
    hidden: bool,
}

/// What an app sent: the request and the icon's fields that came with it.
#[derive(Debug, PartialEq)]
struct Request {
    kind: u32,
    flags: u32,
    icon: Icon,
}

/// Reads the taskbar message. It has the 32-bit layout of NOTIFYICONDATAW whatever the app is, after a
/// magic number and the request.
fn parse(data: &[u8]) -> Option<Request> {
    let u32_at = |i: usize| data.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    if u32_at(0)? != MAGIC {
        return None;
    }
    let (kind, d) = (u32_at(4)?, 8);
    let flags = u32_at(d + 12)?;
    // Handles are 32 bits wide, sign-extended.
    let handle = |v: u32| v as i32 as isize;
    let tip: Vec<u16> = data.get(d + 24..d + 24 + 256)?.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    let (state, mask) = (u32_at(d + 280)?, u32_at(d + 284)?);
    let guid = (flags & NIF_GUID != 0).then(|| data.get(d + 936..d + 952).and_then(|g| g.try_into().ok())).flatten();
    Some(Request {
        kind,
        flags,
        icon: Icon {
            app: handle(u32_at(d + 4)?),
            id: u32_at(d + 8)?,
            guid,
            callback: u32_at(d + 16)?,
            version: u32_at(d + 800)?,
            image: handle(u32_at(d + 20)?),
            tip: String::from_utf16_lossy(&tip),
            hidden: flags & NIF_STATE != 0 && state & mask & NIS_HIDDEN != 0,
        },
    })
}

/// Keeps the list as the real tray would. Returns whether anything to draw changed.
fn apply(icons: &mut Vec<Icon>, r: Request) -> bool {
    let same = |i: &Icon| if r.icon.guid.is_some() { i.guid == r.icon.guid } else { i.app == r.icon.app && i.id == r.icon.id };
    let at = icons.iter().position(same);
    match (r.kind, at) {
        (NIM_DELETE, Some(i)) => {
            icons.remove(i);
        }
        (NIM_SETVERSION, Some(i)) => {
            icons[i].version = r.icon.version;
            return false;
        }
        // An app that was running before this only sends changes: take the icon from the first one.
        (NIM_ADD | NIM_MODIFY, None) => icons.push(Icon { version: 0, ..r.icon }),
        (NIM_ADD | NIM_MODIFY, Some(i)) => {
            let (old, new) = (&mut icons[i], r.icon);
            old.app = new.app;
            if r.flags & NIF_MESSAGE != 0 {
                old.callback = new.callback;
            }
            if r.flags & NIF_ICON != 0 {
                old.image = new.image;
            }
            if r.flags & NIF_TIP != 0 {
                old.tip = new.tip;
            }
            if r.flags & NIF_STATE != 0 {
                old.hidden = new.hidden;
            }
        }
        _ => return false,
    }
    true
}

#[derive(Default)]
struct State {
    icons: Vec<Icon>,
    /// The window that gets the messages, and the one that shows the icons.
    hook: isize,
    view: isize,
    messages: u32,
    refused: u32,
    /// How often the taskbar had moved above the hook.
    lost_top: u32,
}

thread_local!(static STATE: RefCell<State> = RefCell::default());

fn window(raw: isize) -> HWND {
    HWND(raw as *mut _)
}

/// The real taskbar: the other window of that class.
fn taskbar() -> Option<HWND> {
    let mine = STATE.with_borrow(|s| s.hook);
    let mut after = None;
    loop {
        let found = unsafe { FindWindowExW(None, after, TRAY, PCWSTR::null()) }.ok()?;
        if found.0 as isize != mine {
            return Some(found);
        }
        after = Some(found);
    }
}

fn exe(app: isize) -> String {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(window(app), Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return format!("pid {pid}") };
        let (mut buf, mut len) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        let path = String::from_utf16_lossy(&buf[..if ok { len as usize } else { 0 }]);
        path.rsplit('\\').next().unwrap_or_default().to_string()
    }
}

/// The hidden stand-in taskbar.
extern "system" fn hook_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_COPYDATA => {
                let began = Instant::now();
                let copy = &*(lparam.0 as *const COPYDATASTRUCT);
                let request = (copy.dwData == 1).then(|| parse(std::slice::from_raw_parts(copy.lpData.cast(), copy.cbData as usize))).flatten();
                // Passed on first, so the real tray stays right whatever happens here.
                let mut answer = 0usize;
                if let Some(real) = taskbar() {
                    SendMessageTimeoutW(real, msg, wparam, lparam, SMTO_ABORTIFHUNG, 1000, Some(&mut answer));
                }
                if let Some(r) = request {
                    let added = r.kind == NIM_ADD;
                    let names = ["add", "change", "delete", "focus", "version"];
                    println!("{:>7} {:<24} id {:<6} taskbar said {answer} in {:?}  {:?}", names.get(r.kind as usize).unwrap_or(&"?"), exe(r.icon.app), r.icon.id, began.elapsed(), r.icon.tip);
                    let view = STATE.with_borrow_mut(|s| {
                        s.messages += 1;
                        s.refused += u32::from(added && answer == 0);
                        apply(&mut s.icons, r).then_some(s.view)
                    });
                    if let Some(view) = view {
                        let _ = InvalidateRect(Some(window(view)), None, true);
                    }
                    // Asked to add again (--ask), the taskbar refuses an icon it already has. Some apps would
                    // take that as a failure and drop theirs.
                    if added {
                        answer = 1;
                    }
                }
                LRESULT(answer as isize)
            }
            // Stay above the real taskbar. A real version must do this without a timer; this counts how
            // often it's needed at all.
            WM_TIMER => {
                if FindWindowW(TRAY, PCWSTR::null()).is_ok_and(|top| top != hwnd) {
                    STATE.with_borrow_mut(|s| s.lost_top += 1);
                    println!("the taskbar moved above the hook: going back on top");
                    let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
                LRESULT(0)
            }
            // Anything else apps send the taskbar.
            _ if msg >= WM_USER => match taskbar() {
                Some(real) => {
                    let mut answer = 0usize;
                    SendMessageTimeoutW(real, msg, wparam, lparam, SMTO_ABORTIFHUNG, 1000, Some(&mut answer));
                    LRESULT(answer as isize)
                }
                None => DefWindowProcW(hwnd, msg, wparam, lparam),
            },
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/// The icon at a point in the view, of those still there and not hidden.
fn shown(s: &State) -> Vec<Icon> {
    s.icons.iter().filter(|i| !i.hidden).cloned().collect()
}

fn at(lparam: LPARAM) -> Option<Icon> {
    let (x, y) = ((lparam.0 & 0xffff) as i16 as i32, (lparam.0 >> 16 & 0xffff) as i16 as i32);
    let index = (y / CELL) * COLUMNS + x / CELL;
    (x < COLUMNS * CELL).then(|| STATE.with_borrow(shown).get(index as usize).cloned()).flatten()
}

/// The messages an icon's app expects for a click, by the version it asked for: (wparam, lparam) each.
fn click(icon: &Icon, right: bool, (x, y): (i32, i32)) -> Vec<(usize, isize)> {
    let (down, up) = if right { (WM_RBUTTONDOWN, WM_RBUTTONUP) } else { (WM_LBUTTONDOWN, WM_LBUTTONUP) };
    let mut events = vec![down, up];
    if icon.version >= 3 {
        events.push(if right { WM_CONTEXTMENU } else { WM_USER }); // WM_USER here is NIN_SELECT
    }
    let point = (x as u16 as usize) | (y as u16 as usize) << 16;
    events.into_iter().map(|e| if icon.version >= 4 { (point, e as isize | (icon.id as isize) << 16) } else { (icon.id as usize, e as isize) }).collect()
}

extern "system" fn view_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint);
                for (n, icon) in STATE.with_borrow(shown).iter().enumerate() {
                    let (x, y) = (n as i32 % COLUMNS * CELL + 10, n as i32 / COLUMNS * CELL + 10);
                    if DrawIconEx(dc, x, y, HICON(icon.image as *mut _), 24, 24, 0, None, DI_NORMAL).is_err() {
                        Rectangle(dc, x, y, x + 24, y + 24).ok().ok(); // no picture (yet)
                    }
                }
                let _ = EndPaint(hwnd, &paint);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let title = at(lparam).map_or("Tray test: click or right-click an icon".into(), |i| format!("{} ({})", i.tip.replace('\n', " "), exe(i.app)));
                let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
                let _ = SetWindowTextW(hwnd, PCWSTR(title.as_ptr()));
                LRESULT(0)
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                if let Some(icon) = at(lparam) {
                    let right = msg == WM_RBUTTONUP;
                    let (mut p, mut pid) = (POINT::default(), 0);
                    let _ = GetCursorPos(&mut p);
                    GetWindowThreadProcessId(window(icon.app), Some(&mut pid));
                    let front = AllowSetForegroundWindow(pid).is_ok(); // or its menu opens behind, or won't close
                    let sent = click(&icon, right, (p.x, p.y)).into_iter().all(|(w, l)| PostMessageW(Some(window(icon.app)), icon.callback, WPARAM(w), LPARAM(l)).is_ok());
                    println!("{} {}: sent {sent}, may come to the front {front}, version {}", if right { "right-click" } else { "click" }, exe(icon.app), icon.version);
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn main() -> windows::core::Result<()> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let real = FindWindowW(TRAY, PCWSTR::null());
        println!("the real taskbar: {}", if real.is_ok() { "found" } else { "not found" });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(hook_proc), hInstance: instance, lpszClassName: TRAY, ..Default::default() });
        let hook = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, TRAY, w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(instance), None)?;
        STATE.with_borrow_mut(|s| s.hook = hook.0 as isize);
        let _ = SetWindowPos(hook, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        SetTimer(Some(hook), TOP_TIMER, 1000, None);

        let class = w!("TraySpikeView");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(view_proc), hInstance: instance, lpszClassName: class, hbrBackground: GetSysColorBrush(COLOR_BTNFACE), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let view = CreateWindowExW(WS_EX_TOPMOST, class, w!("Tray test: click or right-click an icon"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 200, 200, COLUMNS * CELL + 24, 5 * CELL, None, None, Some(instance), None)?;
        STATE.with_borrow_mut(|s| s.view = view.0 as isize);
        println!("in front of the taskbar: {}", FindWindowW(TRAY, PCWSTR::null()).is_ok_and(|top| top == hook));
        if std::env::args().any(|a| a == "--ask") {
            println!("asking every app to add its icon again");
            SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0))?;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = DestroyWindow(hook); // from here every app talks to the real taskbar again
        STATE.with_borrow(|s| {
            println!("\n{} icons, {} messages, {} adds the taskbar refused, lost the top {} times", s.icons.len(), s.messages, s.refused, s.lost_top);
            for i in &s.icons {
                println!("  {:<24} version {} {}{:?}", exe(i.app), i.version, if i.hidden { "hidden " } else { "" }, i.tip);
            }
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(kind: u32, app: u32, id: u32, flags: u32, tip: &str, version: u32) -> Vec<u8> {
        let mut d = vec![0u8; 8 + 956];
        let mut put = |i: usize, v: u32| d[i..i + 4].copy_from_slice(&v.to_le_bytes());
        for (i, v) in [(0, MAGIC), (4, kind), (8, 956), (12, app), (16, id), (20, flags), (24, 0x401), (28, 77), (8 + 800, version)] {
            put(i, v);
        }
        for (i, c) in tip.encode_utf16().enumerate() {
            d[32 + i * 2..34 + i * 2].copy_from_slice(&c.to_le_bytes());
        }
        d
    }

    #[test]
    fn follows_an_icon() {
        let mut icons = Vec::new();
        assert!(apply(&mut icons, parse(&message(NIM_ADD, 5, 1, 7, "Hello", 0)).unwrap()));
        assert_eq!((icons[0].app, icons[0].callback, icons[0].image, icons[0].tip.as_str()), (5, 0x401, 77, "Hello"));
        apply(&mut icons, parse(&message(NIM_SETVERSION, 5, 1, 0, "", 4)).unwrap());
        apply(&mut icons, parse(&message(NIM_MODIFY, 5, 1, NIF_TIP, "Changed", 0)).unwrap());
        assert_eq!((icons.len(), icons[0].version, icons[0].image, icons[0].tip.as_str()), (1, 4, 77, "Changed"));
        apply(&mut icons, parse(&message(NIM_ADD, 6, 1, 7, "Other app", 0)).unwrap());
        apply(&mut icons, parse(&message(NIM_DELETE, 5, 1, 0, "", 0)).unwrap());
        assert_eq!((icons.len(), icons[0].app), (1, 6));
        assert_eq!(parse(&[0; 964]), None, "not a tray message");
        assert_eq!(parse(&message(0, 5, 1, 7, "", 0)[..100]), None, "cut short");
    }

    #[test]
    fn clicks_by_version() {
        let mut icon = parse(&message(NIM_ADD, 5, 9, 7, "", 0)).unwrap().icon;
        assert_eq!(click(&icon, false, (3, 4)), [(9, 0x201), (9, 0x202)]);
        icon.version = 4;
        assert_eq!(click(&icon, true, (3, 4)), [(0x40003, 0x90204), (0x40003, 0x90205), (0x40003, 0x9007b)]);
    }
}
