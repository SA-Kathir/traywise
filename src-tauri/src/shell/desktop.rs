//! A live, sharp picture of the desktop behind the panel, for the Glass look to bend.
//!
//! Windows can hand an app a *drawing object* that shows other windows (it is how the taskbar's
//! previews work). The object can be placed, scaled and blurred like any other, but there is no way
//! to read its pixels, so the "never read the desktop" rule still holds.
//!
//! The functions behind it have no name and no documentation, only numbers in dwmapi.dll (VLC and others
//! use the same ones). So: Windows 11 only, every step may fail, and `Glass` falls back to Windows' documented
//! blur when one does. `panel.rs` also stops trying after a crash here.

use std::ffi::c_void;

use windows::{
    UI::Composition::{Compositor, ContainerVisual, Visual},
    Wdk::System::SystemServices::RtlGetVersion,
    Win32::{
        Foundation::{E_NOTIMPL, HWND, RECT, SIZE},
        Graphics::{
            DirectComposition::IDCompositionDesktopDevice,
            Dwm::{
                DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE, DWM_TNP_SOURCECLIENTAREAONLY,
                DWM_TNP_VISIBLE, DWMWA_CLOAK, DwmSetWindowAttribute,
            },
        },
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect},
        System::{
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            SystemInformation::OSVERSIONINFOW,
            WinRT::RoGetActivationFactory,
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetShellWindow, GetWindowRect, SW_SHOWNOACTIVATE, ShowWindow, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            WS_POPUP,
        },
    },
    core::{BOOL, Error, GUID, HRESULT, IUnknown, Interface, PCSTR, Result, h, s, w},
};
use windows_numerics::Vector3;

/// dwmapi.dll's functions by number, as they are since Windows 11 (build 22000).
const CREATE_THUMBNAIL: usize = 147;
const CREATE_WINDOWS: usize = 163;
const UPDATE_WINDOWS: usize = 164;
const FIRST_BUILD: u32 = 22000;
/// DWM_TNP_ENABLE3D, and the thumbnail flag that makes one of the desktop.
const THUMBNAIL_3D: u32 = 0x0400_0000;
const OF_DESKTOP: u32 = 2;
/// SetWindowCompositionAttribute's "leave this window out of previews".
const WITHOUT_PREVIEW: u32 = 0xD;

type CreateThumbnail =
    unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;
type CreateWindows = unsafe extern "system" fn(HWND, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;
type UpdateWindows = unsafe extern "system" fn(isize, *const HWND, u32, *const HWND, u32, *const RECT, *const SIZE, u32) -> HRESULT;

#[repr(C)]
struct Attribute {
    which: u32,
    value: *const c_void,
    size: usize,
}
type SetAttribute = unsafe extern "system" fn(HWND, *const Attribute) -> BOOL;

pub struct Desktop {
    /// The window whose glass it is for: left out of the picture.
    panel: HWND,
    /// Windows only gives the picture to a window that is itself left out of previews: a hidden one, so the
    /// panel keeps its own.
    asker: HWND,
    /// The whole screen (every monitor), moved so the part behind the panel is in view.
    screen: ContainerVisual,
    /// The wallpaper once more, over the windows: the whole of it, fitted to the panel.
    fitted: ContainerVisual,
    windows: isize,
    update: UpdateWindows,
}

/// A compositor that also takes drawing objects of the older kind, which the picture is. (Windows' own
/// classes for mixing the two, not documented either.)
pub fn compositor() -> Result<Compositor> {
    const FACTORY: GUID = GUID::from_u128(0x22118adf_23f1_4801_bcfa_66cbf48cc51b);
    type Create = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
    if build() < FIRST_BUILD {
        return Err(E_NOTIMPL.into());
    }
    unsafe {
        let factory: IUnknown = RoGetActivationFactory(h!("Windows.UI.Composition.Compositor"))?;
        let mut found = std::ptr::null_mut();
        factory.query(&FACTORY, &mut found).ok()?;
        let found = IUnknown::from_raw(found); // (let go of at the end)
        // The first method after the six every such class starts with.
        let create: Create = std::mem::transmute(*(*(found.as_raw() as *const *const usize)).add(6));
        let mut made = std::ptr::null_mut();
        create(found.as_raw(), std::ptr::null_mut(), std::ptr::null_mut(), &Compositor::IID, &mut made).ok()?;
        Ok(Compositor::from_raw(made))
    }
}

fn build() -> u32 {
    let mut version = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
    let _ = unsafe { RtlGetVersion(&mut version) };
    version.dwBuildNumber
}

impl Desktop {
    /// Puts the picture in `into`: the wallpaper, and the open windows over it. `place` then says which part.
    pub fn new(compositor: &Compositor, panel: HWND, into: &ContainerVisual) -> Result<Self> {
        unsafe {
            let dwm = GetModuleHandleW(w!("dwmapi.dll"))?;
            let user = GetModuleHandleW(w!("user32.dll"))?;
            let numbered = |n: usize| GetProcAddress(dwm, PCSTR(n as *const u8)).ok_or_else(|| Error::from(E_NOTIMPL));
            let thumbnail: CreateThumbnail = std::mem::transmute(numbered(CREATE_THUMBNAIL)?);
            let create: CreateWindows = std::mem::transmute(numbered(CREATE_WINDOWS)?);
            let update: UpdateWindows = std::mem::transmute(numbered(UPDATE_WINDOWS)?);
            let set: SetAttribute =
                std::mem::transmute(GetProcAddress(user, s!("SetWindowCompositionAttribute")).ok_or_else(|| Error::from(E_NOTIMPL))?);
            let device: IDCompositionDesktopDevice = compositor.cast()?;

            let asker = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None)?;
            // From here on dropping it closes the hidden window.
            let mut desktop = Self { panel, asker, screen: compositor.CreateContainerVisual()?, fitted: compositor.CreateContainerVisual()?, windows: 0, update };
            let yes = BOOL(1);
            let _ = ShowWindow(asker, SW_SHOWNOACTIVATE); // cloaked right away: shown to Windows, but not to anyone
            DwmSetWindowAttribute(asker, DWMWA_CLOAK, &yes as *const _ as *const c_void, size_of::<BOOL>() as u32)?;
            set(asker, &Attribute { which: WITHOUT_PREVIEW, value: &yes as *const _ as *const c_void, size: size_of::<BOOL>() }).ok()?;

            let shell = GetShellWindow();
            let mut r = RECT::default();
            GetWindowRect(shell, &mut r)?;
            let whole = RECT { left: 0, top: 0, right: r.right - r.left, bottom: r.bottom - r.top };
            let properties = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY | THUMBNAIL_3D,
                rcDestination: whole,
                rcSource: whole,
                opacity: 255,
                fVisible: true.into(),
                fSourceClientAreaOnly: false.into(),
            };
            for into in [&desktop.screen, &desktop.fitted] {
                let (mut wallpaper, mut id) = (std::ptr::null_mut(), 0);
                thumbnail(panel, shell, OF_DESKTOP, &properties, device.as_raw(), &mut wallpaper, &mut id).ok()?;
                into.Children()?.InsertAtTop(&IUnknown::from_raw(wallpaper).cast::<Visual>()?)?;
            }
            let mut windows = std::ptr::null_mut();
            create(asker, device.as_raw(), &mut windows, &mut desktop.windows).ok()?;
            let windows: Visual = IUnknown::from_raw(windows).cast()?;
            desktop.screen.Children()?.InsertAtTop(&windows)?;
            into.Children()?.InsertAtTop(&desktop.screen)?;
            into.Children()?.InsertAtTop(&desktop.fitted)?;
            Ok(desktop)
        }
    }

    /// Shows the part of the desktop behind `window` (its place on the screen), with the windows open now,
    /// and over it, `wallpaper` strong (0 to 1), the wallpaper of the screen it is on, all of it.
    pub fn place(&self, window: RECT, wallpaper: f32) -> Result<()> {
        // Always the whole screen: Windows ignores, without an error, an area that is partly off it, and the
        // panel's margin can be.
        let mut all = RECT::default();
        unsafe {
            GetWindowRect(GetShellWindow(), &mut all)?;
            self.screen.SetOffset(Vector3 { X: (all.left - window.left) as f32, Y: (all.top - window.top) as f32, Z: 0.0 })?;
            let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(MonitorFromRect(&window, MONITOR_DEFAULTTONEAREST), &mut monitor).ok()?;
            let m = monitor.rcMonitor;
            let (w, h) = ((window.right - window.left) as f32, (window.bottom - window.top) as f32);
            let by = (w / (m.right - m.left) as f32).max(h / (m.bottom - m.top) as f32);
            // The middle of the screen in the middle of the panel.
            let (x, y) = ((m.left + m.right) as f32 / 2.0 - all.left as f32, (m.top + m.bottom) as f32 / 2.0 - all.top as f32);
            self.fitted.SetScale(Vector3 { X: by, Y: by, Z: 1.0 })?;
            self.fitted.SetOffset(Vector3 { X: w / 2.0 - x * by, Y: h / 2.0 - y * by, Z: 0.0 })?;
            self.fitted.SetOpacity(wallpaper)?;
            let without = [self.panel, self.asker];
            let size = SIZE { cx: all.right - all.left, cy: all.bottom - all.top };
            (self.update)(self.windows, std::ptr::null(), 0, without.as_ptr(), without.len() as u32, &all, &size, 1).ok()
        }
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.asker) };
    }
}
