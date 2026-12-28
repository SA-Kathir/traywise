//! The Glass look's glass.
//!
//! Windows' own compositor draws a blurred copy of whatever is behind the panel, and bends it: the panel
//! and each tile are pieces of glass that enlarge the blur a little, more so towards their rim, and
//! light the rim up in the blur's own colours. The page above stays transparent and paints only the tint,
//! the edges and the shadows. Traywise never sees any of those pixels: it all happens inside Windows,
//! so the "never read the desktop" rule still holds.
//!
//! How, since Windows refuses to transform a backdrop brush ("Backdrop brushes cannot be transformed"):
//! one sprite with the host backdrop brush covers the window, unseen. Each piece of glass is a few rings,
//! one inside the other, and each ring is a live mirror of that sprite, enlarged a bit more than the ring
//! inside it, through a layer that makes it richer and brighter. Moving a piece only moves visuals.
//! With nothing moving behind the panel this costs nothing; with a video behind it, a few percent of a
//! laptop's graphics chip (measured with 14 pieces of 10 rings, 2026-12-28).
//!
//! It works with `no_redirection_bitmap`, focused or not, on the thread that owns the window, which needs
//! a dispatcher queue. Windows decides how strong the blur is.
//!
//! This module only creates and moves the glass; `panel.rs` decides when it exists.

use std::cell::RefCell;

use windows::{
    Foundation::{IPropertyValue, PropertyValue},
    Graphics::Effects::{IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl},
    System::DispatcherQueueController,
    UI::Composition::{
        CompositionEffectBrush, CompositionEffectSourceParameter, CompositionRoundedRectangleGeometry, Compositor, ContainerVisual,
        Desktop::DesktopWindowTarget, InsetClip, LayerVisual, RedirectVisual, SpriteVisual,
    },
    Win32::{
        Foundation::{E_BOUNDS, E_INVALIDARG, HWND},
        Graphics::{
            Direct2D::{CLSID_D2D1Exposure, CLSID_D2D1Saturation},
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

/// DWMWA_USE_HOSTBACKDROPBRUSH: lets a visual use the blurred desktop behind this window.
const USE_HOST_BACKDROP_BRUSH: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(17);

/// The Clear background: how much of the panel's glass and of a tile's glass is there (the rest is the
/// sharp desktop showing through).
const CLEAR_PANEL: f32 = 0.4;
const CLEAR_TILE: f32 = 0.85;

/// What a piece of glass is. Tiles and lit tiles have as many rings, so one can turn into the other.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Panel,
    Tile,
    Lit,
}

/// How a kind bends and lights: the rings, how wide each is and how far the rim is bent (logical
/// pixels), and how much brighter the rim is (in stops, as in photography).
fn optics(kind: Kind) -> (usize, f32, f32, f32) {
    match kind {
        Kind::Panel => (7, 2.4, 32.0, 0.6),
        Kind::Tile => (6, 1.7, 22.0, 0.8),
        Kind::Lit => (6, 1.7, 22.0, 1.4),
    }
}

/// How far ring `k` of `n` is on its way to the rim: 1 at the rim, 0 in the middle.
fn towards_rim(k: usize, n: usize) -> f32 {
    1.0 - k as f32 / (n - 1) as f32
}

/// How much to enlarge something `size` wide so that its edge shows what is `shift` further in.
fn enlarge(size: f32, shift: f32) -> f32 {
    let half = (size / 2.0).max(1.0);
    1.0 / (1.0 - (shift / half).min(0.4))
}

/// The panel's glass and its tiles'. Keep it alive for as long as it should show; dropping it removes it.
pub struct Glass {
    // Held only so they live as long as the visuals.
    _queue: Option<DispatcherQueueController>,
    _target: DesktopWindowTarget,
    compositor: Compositor,
    root: ContainerVisual,
    /// The blur the pieces mirror. It covers the window and is always drawn, though never seen itself: a
    /// blur that starts hidden, shrunk or moved away may never draw when shown later.
    blur: SpriteVisual,
    /// The colour of each ring, per kind: shared, as they are the same for every piece.
    colours: Vec<(Kind, Vec<CompositionEffectBrush>)>,
    panel: Lens,
    tiles: Vec<Lens>,
    clear: bool,
}

/// One piece of glass.
struct Lens {
    kind: Kind,
    /// Where it is, and how much of it is cut off at the edges of what scrolls.
    frame: ContainerVisual,
    cut: InsetClip,
    /// Its rings flattened into one picture, so it can be see-through as a whole.
    group: LayerVisual,
    rings: Vec<Ring>,
    /// What it was last told, so nothing is asked of Windows while it stays the same.
    last: Option<(Shape, f32, f32)>,
}

struct Ring {
    hold: ContainerVisual,
    outline: CompositionRoundedRectangleGeometry,
    layer: LayerVisual,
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
    /// Switched on: a brighter rim.
    pub lit: bool,
    /// How much is scrolled out of sight at the left, top, right and bottom.
    pub cut: [f32; 4],
}

// shortcut: the composition objects are free-threaded, but Traywise only touches them from the
// thread that owns the window; revisit if the glass ever moves between threads.
unsafe impl Send for Glass {}
unsafe impl Sync for Glass {}

/// Where the panel sits, in physical pixels inside the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The window's area pulled in by `margin` on every side (the room a shadow needs). Never negative.
pub fn inset(window_width: f32, window_height: f32, margin: f32) -> Rect {
    Rect { x: margin, y: margin, width: (window_width - 2.0 * margin).max(0.0), height: (window_height - 2.0 * margin).max(0.0) }
}

impl Glass {
    /// Makes the glass of `hwnd`. Call on the thread that owns the window, then `set_panel`.
    pub fn attach(hwnd: HWND) -> Result<Self> {
        unsafe {
            // The compositor needs a dispatcher queue on this thread. If one exists already this
            // fails, which is fine: the existing one is used.
            let options = DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            };
            let queue = CreateDispatcherQueueController(options).ok();

            let on = BOOL(1);
            DwmSetWindowAttribute(hwnd, USE_HOST_BACKDROP_BRUSH, &on as *const _ as *const _, size_of::<BOOL>() as u32)?;

            let compositor = Compositor::new()?;
            let interop: ICompositorDesktopInterop = compositor.cast()?;
            let target = interop.CreateDesktopWindowTarget(hwnd, false)?;
            let root = compositor.CreateContainerVisual()?;
            target.SetRoot(&root)?;

            let blur = compositor.CreateSpriteVisual()?;
            blur.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
            let unseen = compositor.CreateContainerVisual()?;
            unseen.SetOpacity(0.0)?;
            unseen.Children()?.InsertAtTop(&blur)?;
            root.Children()?.InsertAtTop(&unseen)?;

            let mut colours = Vec::new();
            for kind in [Kind::Panel, Kind::Tile, Kind::Lit] {
                colours.push((kind, ring_colours(&compositor, kind)?));
            }
            let panel = Lens::new(&compositor, &root, &blur, &colours, Kind::Panel)?;
            Ok(Self { _queue: queue, _target: target, compositor, root, blur, colours, panel, tiles: Vec::new(), clear: false })
        }
    }

    /// Puts the panel's glass at `rect` of a window of that size (after either changed), at full strength
    /// or as the `clear` background. `scale` is the screen's (1.25 for 125 %).
    pub fn set_panel(&mut self, window: (f32, f32), rect: Rect, scale: f32, clear: bool) -> Result<()> {
        self.clear = clear;
        self.blur.SetSize(Vector2 { X: window.0, Y: window.1 })?;
        for lens in self.tiles.iter_mut().chain([&mut self.panel]) {
            for ring in &lens.rings {
                ring.mirror.SetSize(Vector2 { X: window.0, Y: window.1 })?;
            }
            lens.last = None;
        }
        let Rect { x, y, width, height } = rect;
        let shape = Shape { x, y, width, height, radius: 0.0, opacity: 1.0, lit: false, cut: [0.0; 4] };
        self.panel.place(shape, scale, if clear { CLEAR_PANEL } else { 1.0 })?;
        self.panel.frame.SetIsVisible(true)
    }

    /// Glass under these tiles, cards and bars, and no others. Pieces are made as needed and reused.
    pub fn set_shapes(&mut self, shapes: &[Shape], scale: f32) -> Result<()> {
        while self.tiles.len() < shapes.len() {
            let lens = Lens::new(&self.compositor, &self.root, &self.blur, &self.colours, Kind::Tile)?;
            let size = self.blur.Size()?;
            for ring in &lens.rings {
                ring.mirror.SetSize(size)?;
            }
            self.tiles.push(lens);
        }
        let strength = if self.clear { CLEAR_TILE } else { 1.0 };
        for (i, lens) in self.tiles.iter_mut().enumerate() {
            let Some(shape) = shapes.get(i) else {
                lens.frame.SetIsVisible(false)?;
                continue;
            };
            lens.colour(if shape.lit { Kind::Lit } else { Kind::Tile }, &self.colours)?;
            lens.place(*shape, scale, strength)?;
            lens.frame.SetIsVisible(true)?;
        }
        Ok(())
    }

    /// No glass, for the other looks. The blur itself keeps being drawn, unseen (see `blur`).
    pub fn hide(&mut self) -> Result<()> {
        self.panel.frame.SetIsVisible(false)?;
        self.set_shapes(&[], 1.0)
    }
}

impl Lens {
    fn new(c: &Compositor, root: &ContainerVisual, blur: &SpriteVisual, colours: &[(Kind, Vec<CompositionEffectBrush>)], kind: Kind) -> Result<Self> {
        let frame = c.CreateContainerVisual()?;
        let cut = c.CreateInsetClip()?;
        frame.SetClip(&cut)?;
        let group = c.CreateLayerVisual()?;
        frame.Children()?.InsertAtTop(&group)?;
        let mut rings = Vec::new();
        for _ in 0..optics(kind).0 {
            // (The outline is on a container round the layer: on the layer itself it has no effect.)
            let hold = c.CreateContainerVisual()?;
            let outline = c.CreateRoundedRectangleGeometry()?;
            let clip = c.CreateGeometricClip()?;
            clip.SetGeometry(&outline)?;
            hold.SetClip(&clip)?;
            let layer = c.CreateLayerVisual()?;
            let mirror = c.CreateRedirectVisualWithSourceVisual(blur)?;
            layer.Children()?.InsertAtTop(&mirror)?;
            hold.Children()?.InsertAtTop(&layer)?;
            group.Children()?.InsertAtTop(&hold)?;
            rings.push(Ring { hold, outline, layer, mirror });
        }
        frame.SetIsVisible(false)?;
        root.Children()?.InsertAtTop(&frame)?;
        let mut lens = Self { kind, frame, cut, group, rings, last: None };
        lens.paint(colours)?;
        Ok(lens)
    }

    fn colour(&mut self, kind: Kind, colours: &[(Kind, Vec<CompositionEffectBrush>)]) -> Result<()> {
        if self.kind == kind {
            return Ok(());
        }
        self.kind = kind;
        self.paint(colours)
    }

    fn paint(&mut self, colours: &[(Kind, Vec<CompositionEffectBrush>)]) -> Result<()> {
        if let Some((_, brushes)) = colours.iter().find(|(k, _)| *k == self.kind) {
            for (ring, brush) in self.rings.iter().zip(brushes) {
                ring.layer.SetEffect(brush)?;
            }
        }
        Ok(())
    }

    fn place(&mut self, s: Shape, scale: f32, strength: f32) -> Result<()> {
        let last = self.last.replace((s, scale, strength));
        if last == self.last {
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
        self.group.SetOpacity(s.opacity * strength)?;
        let (n, step, shift, _) = optics(self.kind);
        for (k, ring) in self.rings.iter().enumerate() {
            let t = towards_rim(k, n);
            let e = k as f32 * step * scale;
            let inner = Vector2 { X: (s.width - 2.0 * e).max(0.0), Y: (s.height - 2.0 * e).max(0.0) };
            ring.hold.SetOffset(Vector3 { X: e, Y: e, Z: 0.0 })?;
            ring.hold.SetSize(inner)?;
            ring.outline.SetSize(inner)?;
            let r = (s.radius.min(s.width / 2.0).min(s.height / 2.0) - e).max(0.0);
            ring.outline.SetCornerRadius(Vector2 { X: r, Y: r })?;
            ring.layer.SetSize(inner)?;
            let bend = (3.0 + shift * t * t) * scale;
            ring.mirror.SetOffset(Vector3 { X: -s.x - e, Y: -s.y - e, Z: 0.0 })?;
            ring.mirror.SetCenterPoint(Vector3 { X: s.x + s.width / 2.0, Y: s.y + s.height / 2.0, Z: 0.0 })?;
            ring.mirror.SetScale(Vector3 { X: enlarge(s.width, bend), Y: enlarge(s.height, bend), Z: 1.0 })?;
        }
        Ok(())
    }
}

/// A kind's rings from the rim inwards: richer colour all through, brighter only close to the rim.
fn ring_colours(c: &Compositor, kind: Kind) -> Result<Vec<CompositionEffectBrush>> {
    let (n, _, _, light) = optics(kind);
    (0..n)
        .map(|k| {
            let t = towards_rim(k, n);
            let blur: IGraphicsEffectSource = CompositionEffectSourceParameter::Create(h!("blur"))?.cast()?;
            let rich = Effect::on(CLSID_D2D1Saturation, 1.15 + 0.35 * t, blur)?;
            let bright = Effect::on(CLSID_D2D1Exposure, 0.05 + light * t * t * t, rich)?;
            c.CreateEffectFactory(&bright.cast::<IGraphicsEffect>()?)?.CreateBrush()
        })
        .collect()
}

/// One of Direct2D's effects with a single number to set, described the way the compositor wants it.
/// (Microsoft's ready-made ones are in Win2D, a whole library.)
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    id: GUID,
    value: IPropertyValue,
    source: IGraphicsEffectSource,
    name: RefCell<HSTRING>,
}

impl Effect {
    fn on(id: GUID, value: f32, source: IGraphicsEffectSource) -> Result<IGraphicsEffectSource> {
        let effect: IGraphicsEffect = Self { id, value: PropertyValue::CreateSingle(value)?.cast()?, source, name: RefCell::default() }.into();
        effect.cast()
    }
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
        Ok(1)
    }
    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        if index == 0 { Ok(self.value.clone()) } else { Err(E_BOUNDS.into()) }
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
    fn inset_pulls_the_panel_in_from_every_side() {
        assert_eq!(inset(450.0, 810.0, 15.0), Rect { x: 15.0, y: 15.0, width: 420.0, height: 780.0 });
    }

    #[test]
    fn inset_never_goes_negative() {
        let r = inset(10.0, 10.0, 30.0);
        assert_eq!((r.width, r.height), (0.0, 0.0));
    }

    #[test]
    fn the_rim_shows_what_is_further_in() {
        // A 100 wide tile bent by 10: its edge, 50 from the middle, shows what is 40 from the middle.
        assert!((50.0 / enlarge(100.0, 10.0) - 40.0).abs() < 0.001);
        // Tiny or empty pieces (a tile rising in) stay sane.
        assert!(enlarge(0.0, 25.0).is_finite() && enlarge(4.0, 25.0) < 2.0);
        assert_eq!((towards_rim(0, 6), towards_rim(5, 6)), (1.0, 0.0));
    }
}
