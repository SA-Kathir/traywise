//! The Glass look's glass.
//!
//! Every tile, card and bar is a lens over the desktop: clear or blurred in the middle, with a wide rim that bends
//! what is behind it, like Apple's liquid glass. The panel between them has no glass: the desktop there is the real
//! one, so you see it bend at each tile. Windows' own compositor draws it all from a live picture of the desktop
//! (`desktop.rs`) that Traywise can place and scale but not read. The page above stays transparent and paints only
//! thin tints, edges and shadows.
//!
//! How: the picture is blurred once, unseen. Each lens is a stack of thin rings, one inside the other, and each ring
//! is a live mirror of that picture, enlarged so that it shows what is further in the closer it is to the rim. Moving
//! a lens only moves visuals. A pressed tile is a stronger lens (`Shape::lift`).
//!
//! Where Windows won't give the picture (it isn't documented), the lenses use its documented blur instead: a host
//! backdrop brush, already blurred, so there is little to see bending.
//!
//! It works with `no_redirection_bitmap`, focused or not, on the thread that owns the window, which needs a
//! dispatcher queue. This module only creates and moves the glass; `panel.rs` decides when it exists.

use std::cell::RefCell;

use windows::{
    Foundation::{IPropertyValue, PropertyValue},
    Graphics::Effects::{IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl},
    System::DispatcherQueueController,
    UI::Composition::{
        CompositionEffectSourceParameter, CompositionRoundedRectangleGeometry, Compositor, ContainerVisual,
        Desktop::DesktopWindowTarget, InsetClip, LayerVisual, RedirectVisual,
    },
    Win32::{
        Foundation::{E_BOUNDS, E_INVALIDARG, HWND, RECT},
        Graphics::{
            Direct2D::{CLSID_D2D1GaussianBlur, CLSID_D2D1Saturation},
            Dwm::{DWMWINDOWATTRIBUTE, DwmSetWindowAttribute},
        },
        System::WinRT::{
            Composition::ICompositorDesktopInterop, CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
            DispatcherQueueOptions,
            Graphics::Direct2D::{GRAPHICS_EFFECT_PROPERTY_MAPPING, IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl},
        },
    },
    core::{BOOL, GUID, HSTRING, Interface, PCWSTR, Result, h, implement},
};
use windows_numerics::{Vector2, Vector3};

use super::desktop::{self, Desktop};

/// DWMWA_USE_HOSTBACKDROPBRUSH: lets a visual use the blurred desktop behind this window.
const USE_HOST_BACKDROP_BRUSH: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(17);

/// How many rings a lens has, how wide its bent rim is, and how far in the very edge looks (logical pixels).
const RINGS: usize = 28;
const RIM: f32 = 22.0;
const DEPTH: f32 = 40.0;
/// How much the middle enlarges what is behind it, at rest and more when pressed.
const ZOOM: f32 = 1.05;
const ZOOM_LIFTED: f32 = 0.16;

/// How much the glass blurs what is behind it (the blur's standard deviation in logical pixels), and how much it
/// strengthens the colours, with the Blurred and the Clear glass.
fn body(clear: bool) -> (f32, f32) {
    if clear { (1.2, 1.15) } else { (6.0, 1.5) }
}

/// How far ring `k` of `n` is on its way to the rim: 1 at the rim, 0 in the middle.
fn towards_rim(k: usize, n: usize) -> f32 {
    1.0 - k as f32 / (n - 1) as f32
}

/// How much to enlarge something `size` wide so that its edge shows what is `shift` further in.
fn enlarge(size: f32, shift: f32) -> f32 {
    let half = (size / 2.0).max(1.0);
    1.0 / (1.0 - (shift / half).min(0.7))
}

/// The tiles' glass. Keep it alive for as long as it should show; dropping it removes it.
pub struct Glass {
    // Held only so they live as long as the visuals.
    _queue: Option<DispatcherQueueController>,
    _target: DesktopWindowTarget,
    compositor: Compositor,
    root: ContainerVisual,
    /// What is behind the window, unseen itself: the live picture of the desktop, or Windows' own blur.
    behind: ContainerVisual,
    desktop: Option<Desktop>,
    /// The same, blurred: what the lenses mirror.
    blurred: LayerVisual,
    tiles: Vec<Lens>,
}

/// One piece of glass.
struct Lens {
    /// Where it is, and how much of it is cut off at the edges of what scrolls.
    frame: ContainerVisual,
    cut: InsetClip,
    /// Its rings flattened into one picture, so it can fade as a whole.
    group: LayerVisual,
    rings: Vec<Ring>,
    /// What it was last told, so nothing is asked of Windows while it stays the same.
    last: Option<(Shape, f32)>,
}

struct Ring {
    hold: ContainerVisual,
    outline: CompositionRoundedRectangleGeometry,
    mirror: RedirectVisual,
}

/// One tile, card or bar, in physical pixels in the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub opacity: f32,
    /// How much is scrolled out of sight at the left, top, right and bottom.
    pub cut: [f32; 4],
    /// How far it is lifted by a press, 0 to 1 (a little over as it swings): a stronger lens.
    pub lift: f32,
}

// shortcut: the composition objects are free-threaded, but Traywise only touches them from the
// thread that owns the window; revisit if the glass ever moves between threads.
unsafe impl Send for Glass {}
unsafe impl Sync for Glass {}

impl Glass {
    /// Makes the glass of `hwnd`, from a live picture of the desktop if `live` and Windows gives one. Call on the thread
    /// that owns the window, then `set_window`.
    pub fn attach(hwnd: HWND, live: bool) -> Result<Self> {
        // The compositor needs a dispatcher queue on this thread. If one exists already this
        // fails, which is fine: the existing one is used.
        let options = DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        };
        let queue = unsafe { CreateDispatcherQueueController(options) }.ok();

        let mut desktop = None;
        let mut made = None;
        if live {
            match desktop::compositor().and_then(|c| {
                let behind = c.CreateContainerVisual()?;
                Ok((Desktop::new(&c, hwnd, &behind)?, c, behind))
            }) {
                Ok((d, c, behind)) => (desktop, made) = (Some(d), Some((c, behind))),
                Err(e) => eprintln!("no live desktop for the glass, using Windows' blur: {e}"),
            }
        }
        let (compositor, behind) = match made {
            Some(m) => m,
            None => {
                let c = Compositor::new()?;
                let behind = c.CreateContainerVisual()?;
                (c, behind)
            }
        };
        if desktop.is_none() {
            let on = BOOL(1);
            unsafe { DwmSetWindowAttribute(hwnd, USE_HOST_BACKDROP_BRUSH, &on as *const _ as *const _, size_of::<BOOL>() as u32)? };
            let blur = compositor.CreateSpriteVisual()?;
            blur.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            blur.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
            behind.Children()?.InsertAtTop(&blur)?;
        }

        let interop: ICompositorDesktopInterop = compositor.cast()?;
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, false)? };
        let root = compositor.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        // Always drawn, though never seen itself: a blur that starts hidden, shrunk or moved away may never
        // draw when shown later.
        let unseen = compositor.CreateContainerVisual()?;
        unseen.SetOpacity(0.0)?;
        unseen.Children()?.InsertAtTop(&behind)?;
        root.Children()?.InsertAtTop(&unseen)?;
        let blurred = compositor.CreateLayerVisual()?;
        let mirror = compositor.CreateRedirectVisualWithSourceVisual(&behind)?;
        mirror.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        blurred.Children()?.InsertAtTop(&mirror)?;
        unseen.Children()?.InsertAtTop(&blurred)?;
        Ok(Self { _queue: queue, _target: target, compositor, root, behind, desktop, blurred, tiles: Vec::new() })
    }

    /// Shows what is behind `window` (its place on the screen): each time it opens or changes. `scale` is the
    /// screen's (1.25 for 125 %).
    pub fn set_window(&mut self, window: RECT, scale: f32, clear: bool) -> Result<()> {
        let size = Vector2 { X: (window.right - window.left) as f32, Y: (window.bottom - window.top) as f32 };
        self.behind.SetSize(size)?;
        self.blurred.SetSize(size)?;
        if let Some(desktop) = &self.desktop {
            desktop.place(window)?;
            let (blur, colour) = body(clear);
            self.blurred.SetEffect(&blurring(&self.compositor, blur * scale, colour)?)?;
        }
        self.tiles.iter_mut().try_for_each(|lens| lens.source_size(size))
    }

    /// Glass under these tiles, cards and bars, and no others. Pieces are made as needed and reused.
    pub fn set_shapes(&mut self, shapes: &[Shape], scale: f32) -> Result<()> {
        while self.tiles.len() < shapes.len() {
            let mut lens = Lens::new(&self.compositor, &self.root, &self.blurred)?;
            lens.source_size(self.blurred.Size()?)?;
            self.tiles.push(lens);
        }
        for (i, lens) in self.tiles.iter_mut().enumerate() {
            match shapes.get(i) {
                Some(shape) => {
                    lens.place(*shape, scale)?;
                    lens.frame.SetIsVisible(true)?;
                }
                None => lens.frame.SetIsVisible(false)?,
            }
        }
        Ok(())
    }

    /// No glass, for the other looks. What is behind keeps being drawn, unseen.
    pub fn hide(&mut self) -> Result<()> {
        self.set_shapes(&[], 1.0)
    }
}

impl Lens {
    fn new(c: &Compositor, root: &ContainerVisual, source: &LayerVisual) -> Result<Self> {
        let frame = c.CreateContainerVisual()?;
        let cut = c.CreateInsetClip()?;
        frame.SetClip(&cut)?;
        let group = c.CreateLayerVisual()?;
        frame.Children()?.InsertAtTop(&group)?;
        let mut rings = Vec::new();
        for _ in 0..RINGS {
            let hold = c.CreateContainerVisual()?;
            let outline = c.CreateRoundedRectangleGeometry()?;
            let clip = c.CreateGeometricClip()?;
            clip.SetGeometry(&outline)?;
            hold.SetClip(&clip)?;
            let mirror = c.CreateRedirectVisualWithSourceVisual(source)?;
            hold.Children()?.InsertAtTop(&mirror)?;
            group.Children()?.InsertAtTop(&hold)?;
            rings.push(Ring { hold, outline, mirror });
        }
        frame.SetIsVisible(false)?;
        root.Children()?.InsertAtTop(&frame)?;
        Ok(Self { frame, cut, group, rings, last: None })
    }

    fn source_size(&mut self, size: Vector2) -> Result<()> {
        self.last = None;
        self.rings.iter().try_for_each(|ring| ring.mirror.SetSize(size))
    }

    fn place(&mut self, s: Shape, scale: f32) -> Result<()> {
        if self.last.replace((s, scale)) == Some((s, scale)) {
            return Ok(());
        }
        let size = Vector2 { X: s.width, Y: s.height };
        self.frame.SetOffset(Vector3 { X: s.x, Y: s.y, Z: 0.0 })?;
        self.frame.SetSize(size)?;
        self.cut.SetLeftInset(s.cut[0])?;
        self.cut.SetTopInset(s.cut[1])?;
        self.cut.SetRightInset(s.cut[2])?;
        self.cut.SetBottomInset(s.cut[3])?;
        self.group.SetSize(size)?;
        self.group.SetOpacity(s.opacity)?;
        // A small tile's rim is narrower, so there is always a middle.
        let rim = (RIM * scale).min(s.width.min(s.height) * 0.4);
        for (k, ring) in self.rings.iter().enumerate() {
            let t = towards_rim(k, RINGS);
            let e = (1.0 - t) * rim;
            let inner = Vector2 { X: (s.width - 2.0 * e).max(0.0), Y: (s.height - 2.0 * e).max(0.0) };
            ring.hold.SetOffset(Vector3 { X: e, Y: e, Z: 0.0 })?;
            ring.hold.SetSize(inner)?;
            ring.outline.SetSize(inner)?;
            let r = (s.radius.min(s.width / 2.0).min(s.height / 2.0) - e).max(0.0);
            ring.outline.SetCornerRadius(Vector2 { X: r, Y: r })?;
            let bend = DEPTH * t * t * scale * (1.0 + 0.5 * s.lift);
            let zoom = ZOOM + ZOOM_LIFTED * s.lift;
            ring.mirror.SetOffset(Vector3 { X: -s.x - e, Y: -s.y - e, Z: 0.0 })?;
            ring.mirror.SetCenterPoint(Vector3 { X: s.x + s.width / 2.0, Y: s.y + s.height / 2.0, Z: 0.0 })?;
            ring.mirror.SetScale(Vector3 { X: zoom * enlarge(inner.X, bend), Y: zoom * enlarge(inner.Y, bend), Z: 1.0 })?;
        }
        Ok(())
    }
}

/// A brush that blurs a layer and strengthens its colours. The edges are the outermost pixels, repeated, not a fade
/// to nothing.
fn blurring(c: &Compositor, deviation: f32, colour: f32) -> Result<windows::UI::Composition::CompositionEffectBrush> {
    let source: IGraphicsEffectSource = CompositionEffectSourceParameter::Create(h!("behind"))?.cast()?;
    let balanced = PropertyValue::CreateUInt32(1)?.cast()?;
    let hard_edges = PropertyValue::CreateUInt32(1)?.cast()?;
    let values = vec![PropertyValue::CreateSingle(deviation)?.cast()?, balanced, hard_edges];
    let blurred: IGraphicsEffect = Effect { id: CLSID_D2D1GaussianBlur, values, source, name: RefCell::default() }.into();
    let values = vec![PropertyValue::CreateSingle(colour)?.cast()?];
    let effect: IGraphicsEffect = Effect { id: CLSID_D2D1Saturation, values, source: blurred.cast()?, name: RefCell::default() }.into();
    c.CreateEffectFactory(&effect)?.CreateBrush()
}

/// One of Direct2D's effects, described the way the compositor wants it.
/// (Microsoft's ready-made ones are in Win2D, a whole library.)
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    id: GUID,
    values: Vec<IPropertyValue>,
    source: IGraphicsEffectSource,
    name: RefCell<HSTRING>,
}

impl IGraphicsEffectSource_Impl for Effect_Impl {}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(self.name.borrow().clone())
    }
    fn SetName(&self, name: &HSTRING) -> Result<()> {
        *self.name.borrow_mut() = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into()) // only asked for when a property is animated by name
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.values.len() as u32)
    }
    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        self.values.get(index as usize).cloned().ok_or(E_BOUNDS.into())
    }
    fn GetSource(&self, _: u32) -> Result<IGraphicsEffectSource> {
        Ok(self.source.clone())
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rim_shows_what_is_further_in() {
        // A 100 wide tile bent by 10: its edge, 50 from the middle, shows what is 40 from the middle.
        assert!((50.0 / enlarge(100.0, 10.0) - 40.0).abs() < 0.001);
        // Tiny or empty pieces (a tile rising in) stay sane.
        assert!(enlarge(0.0, 25.0).is_finite() && enlarge(4.0, 25.0) < 4.0);
        assert_eq!((towards_rim(0, 6), towards_rim(5, 6)), (1.0, 0.0));
    }
}
