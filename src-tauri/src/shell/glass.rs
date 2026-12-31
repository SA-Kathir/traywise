//! The Glass look's glass.
//!
//! Every tile, card and bar is a lens over the desktop, with a rim that bends what is behind it, like Apple's
//! liquid glass. Windows' own compositor draws it all from a live picture of the desktop (`desktop.rs`) that Traywise
//! can place and scale but not read. The page above stays transparent and paints only thin tints, edges and shadows.
//! There is no panel behind them. Two kinds of glass, both flat in the middle and bent steeply in a narrow rim:
//! - Frosted: strongly blurred, under a milky tint (glass.css).
//! - Clear: nearly sharp.
//!
//! Over something plain there is nothing to blur or bend, so the lenses can show the wallpaper instead, and it can be a
//! tray behind them (`settings::GlassWallpaper`).
//!
//! How: the picture is blurred once a frame, unseen. Each lens is a stack of thin rings, one inside the other, and each
//! ring shows that one picture, enlarged so that it shows what is further in the closer it is to the rim. A pressed
//! tile is a stronger lens (`Shape::lift`).
//!
//! Careful: all of this runs in Windows' own compositor, so too much of it stalls the whole PC, not just Traywise.
//! Mirrors of the blurred layer (blurred anew for each) stuttered, a picture of a picture froze the screen, and a grid of
//! 170 patches a tile was too slow. Keep to one shared picture and about 30 pieces a tile, and test changes with a
//! watchdog that stops the app.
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
        CompositionStretch, CompositionSurfaceBrush, CompositionVisualSurface, Desktop::DesktopWindowTarget, InsetClip, LayerVisual, SpriteVisual,
    },
    Win32::{
        Foundation::{E_BOUNDS, E_INVALIDARG, HWND, RECT},
        Graphics::{
            Direct2D::{CLSID_D2D1ColorMatrix, CLSID_D2D1GaussianBlur},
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
use windows_numerics::{Matrix3x2, Vector2, Vector3};

use super::desktop::{self, Desktop};

/// DWMWA_USE_HOSTBACKDROPBRUSH: lets a visual use the blurred desktop behind this window.
const USE_HOST_BACKDROP_BRUSH: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(17);

/// How many rings a lens has: about one a pixel, or the bend shows steps.
const RINGS: usize = 28;
/// How much more a pressed tile enlarges what is behind its middle.
const ZOOM_LIFTED: f32 = 0.16;
/// How far in the very edge looks, in logical pixels, and at most how much of the way to a tile's middle.
const DEPTH: f32 = 60.0;
const REACH: f32 = 0.8;

/// What becomes of the light behind the glass (1 is white): black comes out as `lift`, white as `lift + gain`, and the
/// colours are `colour` times as strong whatever that does to them. Frosted glass evens out light and dark, for the text
/// on it, and stays colourful.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Tone {
    lift: f32,
    gain: f32,
    colour: f32,
}

/// What makes a lens, in logical pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Optics {
    /// The blur's standard deviation.
    blur: f32,
    tone: Tone,
    /// How wide the bent rim is, and at most how much of the tile's smaller side.
    rim: f32,
    share: f32,
}

const FROSTED: Optics = Optics { blur: 10.0, tone: Tone { lift: 0.06, gain: 0.62, colour: 1.25 }, rim: 20.0, share: 0.25 };
const CLEAR: Optics = Optics { blur: 2.2, tone: Tone { lift: 0.0, gain: 1.0, colour: 1.15 }, rim: 24.0, share: 0.36 };

/// How much ring `k` of `n` bends: 1 at the very edge, 0 at the inner end of the rim. The profile of glass with a round
/// edge: steep at first, then gently flat.
fn bend(k: usize, n: usize) -> f32 {
    let t = k as f32 / (n - 1) as f32;
    1.0 - (t * (2.0 - t)).sqrt()
}

/// How much to enlarge something `size` wide so that its edge shows what is `shift` further in.
fn enlarge(size: f32, shift: f32) -> f32 {
    let half = (size / 2.0).max(1.0);
    1.0 / (1.0 - (shift / half).min(0.85))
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
    /// The same, blurred, and the one picture of it that all rings show.
    blurred: LayerVisual,
    picture: CompositionVisualSurface,
    optics: Optics,
    /// What is behind, sharp, as a tray under the lenses.
    tray: ContainerVisual,
    tray_outline: CompositionRoundedRectangleGeometry,
    tiles: Vec<Lens>,
}

/// One piece of glass.
struct Lens {
    /// Where it is, and how much of it is cut off at the edges of what scrolls.
    frame: ContainerVisual,
    cut: InsetClip,
    rings: Vec<Ring>,
    /// What it was last told, so nothing is asked of Windows while it stays the same.
    last: Option<(Shape, f32)>,
}

struct Ring {
    sheet: SpriteVisual,
    /// The picture, moved and enlarged for this ring.
    view: CompositionSurfaceBrush,
    outline: CompositionRoundedRectangleGeometry,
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
        // Always drawn, though never seen itself: a blur that starts hidden, shrunk or moved away may never draw when
        // shown later.
        let unseen = compositor.CreateContainerVisual()?;
        unseen.SetOpacity(0.0)?;
        unseen.Children()?.InsertAtTop(&behind)?;
        root.Children()?.InsertAtTop(&unseen)?;
        let blurred = compositor.CreateLayerVisual()?;
        unseen.Children()?.InsertAtTop(&blurred)?;
        let mirror = compositor.CreateRedirectVisualWithSourceVisual(&behind)?;
        mirror.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        blurred.Children()?.InsertAtTop(&mirror)?;
        // Drawn once a frame, however many rings show it. (Mirrors of the layer itself had Windows blur it anew for
        // every one, hundreds of times a frame: the whole screen stuttered.)
        let picture = compositor.CreateVisualSurface()?;
        picture.SetSourceVisual(&blurred)?;
        let tray = compositor.CreateContainerVisual()?;
        let seen = compositor.CreateRedirectVisualWithSourceVisual(&behind)?;
        seen.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        tray.Children()?.InsertAtTop(&seen)?;
        let tray_outline = compositor.CreateRoundedRectangleGeometry()?;
        let clip = compositor.CreateGeometricClip()?;
        clip.SetGeometry(&tray_outline)?;
        tray.SetClip(&clip)?;
        tray.SetIsVisible(false)?;
        root.Children()?.InsertAtTop(&tray)?;
        let tiles = Vec::new();
        Ok(Self { _queue: queue, _target: target, compositor, root, behind, desktop, blurred, picture, optics: FROSTED, tray, tray_outline, tiles })
    }

    /// Whether it is made from the live picture of the desktop, which the wallpaper is part of.
    pub fn live(&self) -> bool {
        self.desktop.is_some()
    }

    /// Shows what is behind `window` (its place on the screen): each time it opens or changes. `scale` is the screen's
    /// (1.25 for 125 %), and `wallpaper` how much of the wallpaper covers it (0 to 1).
    pub fn set_window(&mut self, window: RECT, scale: f32, clear: bool, wallpaper: f32) -> Result<()> {
        let size = Vector2 { X: (window.right - window.left) as f32, Y: (window.bottom - window.top) as f32 };
        self.optics = if clear { CLEAR } else { FROSTED };
        self.behind.SetSize(size)?;
        self.blurred.SetSize(size)?;
        self.picture.SetSourceSize(size)?;
        self.tray.SetSize(size)?;
        if let Some(desktop) = &self.desktop {
            desktop.place(window, wallpaper)?;
            // How bright the wallpaper is isn't known (it is never read), so clear glass makes sure of its text itself.
            self.optics.tone.gain = self.optics.tone.gain.min(1.0 - 0.4 * wallpaper);
            self.blurred.SetEffect(&blurring(&self.compositor, self.optics.blur * scale, self.optics.tone)?)?;
        }
        self.tiles.iter_mut().for_each(|lens| lens.last = None);
        Ok(())
    }

    /// Shows the tray at this place, or none.
    pub fn set_tray(&self, tray: Option<Shape>) -> Result<()> {
        let Some(s) = tray else { return self.tray.SetIsVisible(false) };
        self.tray_outline.SetOffset(Vector2 { X: s.x, Y: s.y })?;
        self.tray_outline.SetSize(Vector2 { X: s.width, Y: s.height })?;
        self.tray_outline.SetCornerRadius(Vector2 { X: s.radius, Y: s.radius })?;
        self.tray.SetOpacity(s.opacity)?;
        self.tray.SetIsVisible(true)
    }

    /// Glass under these tiles, cards and bars, and no others. Pieces are made as needed and reused.
    pub fn set_shapes(&mut self, shapes: &[Shape], scale: f32) -> Result<()> {
        while self.tiles.len() < shapes.len() {
            self.tiles.push(Lens::new(&self.compositor, &self.root, &self.picture)?);
        }
        for (i, lens) in self.tiles.iter_mut().enumerate() {
            match shapes.get(i) {
                Some(shape) => {
                    lens.place(*shape, scale, self.optics)?;
                    lens.frame.SetIsVisible(true)?;
                }
                None => lens.frame.SetIsVisible(false)?,
            }
        }
        Ok(())
    }

    /// No glass, for the other looks. What is behind keeps being drawn, unseen.
    pub fn hide(&mut self) -> Result<()> {
        self.set_tray(None)?;
        self.set_shapes(&[], 1.0)
    }
}

impl Lens {
    fn new(c: &Compositor, root: &ContainerVisual, picture: &CompositionVisualSurface) -> Result<Self> {
        let frame = c.CreateContainerVisual()?;
        let cut = c.CreateInsetClip()?;
        frame.SetClip(&cut)?;
        let mut rings = Vec::new();
        for _ in 0..RINGS {
            let sheet = c.CreateSpriteVisual()?;
            let view = c.CreateSurfaceBrushWithSurface(picture)?;
            view.SetStretch(CompositionStretch::None)?;
            view.SetHorizontalAlignmentRatio(0.0)?;
            view.SetVerticalAlignmentRatio(0.0)?;
            sheet.SetBrush(&view)?;
            frame.Children()?.InsertAtTop(&sheet)?;
            rings.push(Ring { sheet, view, outline: c.CreateRoundedRectangleGeometry()? });
        }
        frame.SetIsVisible(false)?;
        root.Children()?.InsertAtTop(&frame)?;
        Ok(Self { frame, cut, rings, last: None })
    }

    fn place(&mut self, s: Shape, scale: f32, o: Optics) -> Result<()> {
        let before = self.last.replace((s, scale));
        if before == Some((s, scale)) {
            return Ok(());
        }
        // A tile that only moves (a page sliding by) keeps its rings and only shows another part of the picture.
        let same_size = before.is_some_and(|(b, z)| z == scale && (b.width, b.height, b.radius) == (s.width, s.height, s.radius));
        self.frame.SetOffset(Vector3 { X: s.x, Y: s.y, Z: 0.0 })?;
        self.frame.SetOpacity(s.opacity)?;
        self.frame.SetSize(Vector2 { X: s.width, Y: s.height })?;
        self.cut.SetLeftInset(s.cut[0])?;
        self.cut.SetTopInset(s.cut[1])?;
        self.cut.SetRightInset(s.cut[2])?;
        self.cut.SetBottomInset(s.cut[3])?;
        // A small tile's rim is narrower, and looks less far in: as far across as down, or a wide bar's ends would smear.
        let small = s.width.min(s.height);
        let rim = (o.rim * scale).min(small * o.share);
        let depth = (DEPTH * scale).min(small / 2.0 * REACH) * (1.0 + 0.3 * s.lift);
        let zoom = 1.0 + ZOOM_LIFTED * s.lift;
        for (k, ring) in self.rings.iter().enumerate() {
            let e = rim * k as f32 / (RINGS - 1) as f32;
            let inner = Vector2 { X: (s.width - 2.0 * e).max(0.0), Y: (s.height - 2.0 * e).max(0.0) };
            if !same_size {
                ring.sheet.SetOffset(Vector3 { X: e, Y: e, Z: 0.0 })?;
                ring.sheet.SetSize(inner)?;
                // Past the corners the rings are plain rectangles, which cost Windows much less than rounded ones.
                let r = s.radius.min(s.width / 2.0).min(s.height / 2.0) - e;
                if r > 0.0 {
                    ring.outline.SetSize(inner)?;
                    ring.outline.SetCornerRadius(Vector2 { X: r, Y: r })?;
                    let clip = ring.sheet.Compositor()?.CreateGeometricClip()?;
                    clip.SetGeometry(&ring.outline)?;
                    ring.sheet.SetClip(&clip)?;
                } else {
                    ring.sheet.SetClip(None)?;
                }
            }
            // Enlarged about the tile's middle, which stays where it is.
            let shift = depth * bend(k, RINGS);
            let (x, y) = (zoom * enlarge(inner.X, shift), zoom * enlarge(inner.Y, shift));
            let from = |at: f32, size: f32, by: f32| size / 2.0 - e - (at + size / 2.0) * by;
            let (dx, dy) = (from(s.x, s.width, x), from(s.y, s.height, y));
            ring.view.SetTransformMatrix(Matrix3x2 { M11: x, M12: 0.0, M21: 0.0, M22: y, M31: dx, M32: dy })?;
        }
        Ok(())
    }
}

/// A tone as Direct2D's colour matrix: what red, green, blue, alpha and 1 each add to red, green, blue and alpha.
fn matrix(t: Tone) -> [f32; 20] {
    let mut m = [0.0; 20];
    for (i, luma) in [0.2126, 0.7152, 0.0722].into_iter().enumerate() {
        for j in 0..3 {
            m[i * 4 + j] = luma * (t.gain - t.colour) + if i == j { t.colour } else { 0.0 };
        }
        m[16 + i] = t.lift;
    }
    m[15] = 1.0;
    m
}

/// A brush that blurs a layer and gives it a tone. The edges are the outermost pixels, repeated, not a fade
/// to nothing.
fn blurring(c: &Compositor, deviation: f32, tone: Tone) -> Result<windows::UI::Composition::CompositionEffectBrush> {
    let source: IGraphicsEffectSource = CompositionEffectSourceParameter::Create(h!("behind"))?.cast()?;
    let balanced = PropertyValue::CreateUInt32(1)?.cast()?;
    let hard_edges = PropertyValue::CreateUInt32(1)?.cast()?;
    let values = vec![PropertyValue::CreateSingle(deviation)?.cast()?, balanced, hard_edges];
    let blurred: IGraphicsEffect = Effect { id: CLSID_D2D1GaussianBlur, values, source, name: RefCell::default() }.into();
    let premultiplied = PropertyValue::CreateUInt32(1)?.cast()?;
    let values = vec![PropertyValue::CreateSingleArray(&matrix(tone))?.cast()?, premultiplied, PropertyValue::CreateBoolean(true)?.cast()?];
    let effect: IGraphicsEffect = Effect { id: CLSID_D2D1ColorMatrix, values, source: blurred.cast()?, name: RefCell::default() }.into();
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
    fn frosted_glass_evens_out_light_and_keeps_colour() {
        let m = matrix(FROSTED.tone);
        let seen = |c: [f32; 3]| [0, 1, 2].map(|j| (0..3).map(|i| c[i] * m[i * 4 + j]).sum::<f32>() + m[16 + j]);
        let near = |a: f32, b: f32| (a - b).abs() < 0.001;
        assert!(seen([0.0; 3]).iter().all(|&v| near(v, 0.06)) && seen([1.0; 3]).iter().all(|&v| near(v, 0.68)));
        let red = seen([0.8, 0.2, 0.2]);
        assert!(near(red[0] - red[1], 0.6 * 1.25));
    }

    #[test]
    fn the_rim_shows_what_is_further_in() {
        // A 100 wide tile bent by 10: its edge, 50 from the middle, shows what is 40 from the middle.
        assert!((50.0 / enlarge(100.0, 10.0) - 40.0).abs() < 0.001);
        // Tiny or empty pieces (a tile rising in) stay sane.
        assert!(enlarge(0.0, 25.0).is_finite() && enlarge(4.0, 25.0) < 7.0);
        // Most of the bend is at the very edge.
        assert_eq!((bend(0, 6), bend(5, 6)), (1.0, 0.0));
        assert!(bend(1, 6) < 0.5);
    }
}
