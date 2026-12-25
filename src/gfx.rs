//! Drawing primitives, a layout that reads the window's real size, and text
//! from atlases that hold only the characters each size has drawn.
//!
//! The game lays out in logical units: the logical height is always 480 and
//! the logical width follows the window's shape, so a 640x480 handheld and a
//! 1024x768 one both see 480 units of height, while a wide desktop window
//! simply gets more width. Text atlases are rasterized at the window's pixel
//! size, so letters stay crisp however large the window is.

use raylib_sys::{self as ffi, Camera2D, Color, Font, Image, Rectangle, Texture2D, Vector2};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::ffi::CString;
use std::path::PathBuf;

/// The logical height every layout is computed against.
pub const H: f32 = 480.0;
/// The reference playfield width, used as a minimum and for Store art. The
/// battle itself now fills the whole logical canvas.
pub const FIELD_W: f32 = 360.0;
pub const FIELD_H: f32 = 480.0;
/// The narrowest logical canvas we allow before letterboxing.
const MIN_W: f32 = 300.0;

thread_local! {
    /// The logical width the battle is using this frame. Rules read it when
    /// a stage starts, so tests without a display keep the 360-unit default.
    static FIELD: std::cell::Cell<f32> = const { std::cell::Cell::new(FIELD_W) };
}

/// The playfield's logical width for the current frame.
pub fn field_w() -> f32 {
    FIELD.with(|f| f.get())
}

/// Source Han Sans CN Bold, subset to GB2312 and Latin (SIL Open Font License).
static FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Bold-subset.otf");

pub const fn rgb(hex: u32) -> Color {
    Color { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8, a: 255 }
}

pub fn fade(c: Color, a: f32) -> Color {
    Color { a: (c.a as f32 * a.clamp(0.0, 1.0)) as u8, ..c }
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color { r: l(a.r, b.r), g: l(a.g, b.g), b: l(a.b, b.b), a: l(a.a, b.a) }
}

pub fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn ease_in(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}

/// Overshoots a little and settles: for things that pop in.
pub fn ease_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + t * t * (2.7 * t + 1.7)
}

pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A value that eases toward a target, frame-rate independent.
pub fn approach(current: f32, target: f32, rate: f32, dt: f32) -> f32 {
    current + (target - current) * (1.0 - (-rate * dt).exp())
}

// ---- The view ----------------------------------------------------------

/// The logical canvas this frame: `w` units wide, always `H` tall. The battle
/// fills the whole canvas, so `fx` and `fy` are kept for callers that still
/// use them as the playfield's origin and are zero.
#[derive(Clone, Copy)]
pub struct View {
    pub w: f32,
    pub h: f32,
    /// Window pixels per logical unit.
    pub zoom: f32,
    /// Window pixels per logical unit, counting the display's pixel density.
    pub px: f32,
    /// The playfield's left edge and top edge, in logical units.
    pub fx: f32,
    pub fy: f32,
}

/// How much a frame may draw. A small handheld spends its time on blended
/// pixels and draw calls, so the game steps down here when frames get long.
pub const HIGH: u8 = 0;
pub const MEDIUM: u8 = 1;
pub const LOW: u8 = 2;

thread_local! {
    static FONTS: RefCell<Fonts> = RefCell::new(Fonts::default());
    static QUALITY: std::cell::Cell<u8> = const { std::cell::Cell::new(HIGH) };
    /// Widths already measured, so a label drawn every frame is measured
    /// once rather than sixty times a second.
    static WIDTHS: RefCell<Vec<(i32, String, f32)>> = RefCell::new(Vec::new());
    /// Draw calls issued since the last reset, for the frame budget.
    static DRAWS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Blend-mode passes, each of which submits the batch it interrupted.
    static PASSES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Glows waiting for the frame's single additive pass.
    static LIGHTS: RefCell<Vec<(f32, f32, f32, Color)>> = RefCell::new(Vec::new());
    /// The logical canvas, so a sprite that is off it costs nothing.
    static BOUNDS: std::cell::Cell<(f32, f32, f32, f32)> =
        const { std::cell::Cell::new((-1.0e6, -1.0e6, 1.0e6, 1.0e6)) };
    /// Wrapped paragraphs already broken into lines, so a long description
    /// is measured once instead of every frame.
    static LAYOUTS: RefCell<Vec<(String, f32, f32, Vec<String>)>> = RefCell::new(Vec::new());
}

/// Counts one draw call.
fn drawn(n: u32) {
    DRAWS.with(|d| d.set(d.get() + n));
}

/// Draw calls issued since [`reset_draws`].
pub fn draws() -> u32 {
    DRAWS.with(|d| d.get())
}

pub fn reset_draws() {
    DRAWS.with(|d| d.set(0));
    PASSES.with(|p| p.set(0));
}

/// Blend-mode passes since the last reset: each one makes the renderer submit
/// a batch, so this is what a frame really costs a handheld.
pub fn passes() -> u32 {
    PASSES.with(|p| p.get())
}

/// Sets this frame's drawing budget.
pub fn set_quality(q: u8) {
    QUALITY.with(|c| c.set(q.min(LOW)));
}

pub fn quality() -> u8 {
    QUALITY.with(|c| c.get())
}

/// The window's size in pixels, for the settings read-out.
pub fn screen_size() -> (i32, i32) {
    unsafe { (ffi::GetScreenWidth(), ffi::GetScreenHeight()) }
}

/// Whether the frame can afford decoration that is only there to shine.
pub fn effects() -> bool {
    quality() < LOW
}

/// The drawing area in window pixels and the display's pixel density. On
/// macOS a high-DPI window draws in framebuffer pixels; elsewhere raylib
/// scales points itself.
fn surface() -> (f32, f32, f32) {
    unsafe {
        if cfg!(target_os = "macos") {
            (ffi::GetRenderWidth() as f32, ffi::GetRenderHeight() as f32, 1.0)
        } else {
            (ffi::GetScreenWidth() as f32, ffi::GetScreenHeight() as f32, ffi::GetWindowScaleDPI().x.max(1.0))
        }
    }
}

/// Computes this frame's view and rebuilds text atlases that gained characters.
pub fn begin_frame() -> View {
    let (sw, sh, dpi) = surface();
    // The logical height is 480 and the width follows the window's shape, so
    // the battle uses the whole screen on the R36S, the R36MAX2 and desktop.
    // Only an unusually narrow window letterboxes, below MIN_W units.
    let zoom = (sh / H).min(sw / MIN_W).max(0.05);
    let w = sw / zoom;
    let view = View { w, h: H, zoom, px: zoom * dpi, fx: 0.0, fy: 0.0 };
    FIELD.with(|f| f.set(w));
    BOUNDS.with(|b| b.set((0.0, 0.0, w, H)));
    LIGHTS.with(|l| l.borrow_mut().clear());
    FONTS.with(|f| f.borrow_mut().frame(view.px));
    view
}

/// Sets the logical field width before a scene is posed, ahead of the first
/// frame. Capture and bench both pose before they enter the frame loop.
pub fn sync_field() {
    let (sw, sh, _) = surface();
    // Headless unit tests have no window, so keep the reference width.
    if sw <= 0.0 || sh <= 0.0 {
        return;
    }
    let zoom = (sh / H).min(sw / MIN_W).max(0.05);
    FIELD.with(|f| f.set((sw / zoom).max(FIELD_W)));
}

pub fn camera(view: View, shake: (f32, f32)) -> Camera2D {
    Camera2D {
        offset: v(shake.0 * view.zoom, shake.1 * view.zoom),
        target: v(0.0, 0.0),
        rotation: 0.0,
        zoom: view.zoom,
    }
}

/// Restricts drawing to the playfield. The scissor is in window pixels and
/// does not follow the camera, so the field stays put while its contents
/// shake, and nothing spills into the letterbox margins.
pub fn clip_field(view: &View) {
    unsafe {
        ffi::BeginScissorMode(
            (view.fx * view.zoom) as i32,
            (view.fy * view.zoom) as i32,
            (view.w * view.zoom) as i32,
            (view.h * view.zoom) as i32,
        );
    }
}

pub fn unclip() {
    unsafe { ffi::EndScissorMode() };
}

/// Covers whatever lies outside the logical canvas, in window coordinates.
pub fn letterbox(view: View, c: Color) {
    let (sw, sh, _) = surface();
    let (w, h) = (view.w * view.zoom, view.h * view.zoom);
    let r = |x: f32, y: f32, w: f32, h: f32| unsafe {
        if w > 0.0 && h > 0.0 {
            drawn(1);
            ffi::DrawRectangleRec(Rectangle { x, y, width: w, height: h }, c);
        }
    };
    r(0.0, 0.0, (sw - w) / 2.0, sh);
    r((sw + w) / 2.0, 0.0, (sw - w) / 2.0, sh);
    r(0.0, 0.0, sw, (sh - h) / 2.0);
    r(0.0, (sh + h) / 2.0, sw, (sh - h) / 2.0);
}

// ---- Shapes ------------------------------------------------------------

pub fn rect(x: f32, y: f32, w: f32, h: f32, c: Color) {
    drawn(1);
    unsafe { ffi::DrawRectangleRec(Rectangle { x, y, width: w, height: h }, c) }
}

fn segs(r: f32) -> i32 {
    let most = if quality() == HIGH { 24 } else { 10 };
    ((r / 1.5) as i32).clamp(6, most)
}

pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    if w <= 0.0 || h <= 0.0 || c.a == 0 {
        return;
    }
    drawn(1);
    if quality() == LOW {
        unsafe { ffi::DrawRectangleRec(Rectangle { x, y, width: w, height: h }, c) };
        return;
    }
    let roundness = (2.0 * r / w.min(h)).min(1.0);
    unsafe { ffi::DrawRectangleRounded(Rectangle { x, y, width: w, height: h }, roundness, segs(r), c) }
}

pub fn rrect_lines(x: f32, y: f32, w: f32, h: f32, r: f32, thick: f32, c: Color) {
    if w <= thick || h <= thick || c.a == 0 {
        return;
    }
    let (x, y, w, h) = (x + thick / 2.0, y + thick / 2.0, w - thick, h - thick);
    drawn(1);
    if quality() == LOW {
        unsafe {
            let rect = Rectangle { x: x + thick / 2.0, y: y + thick / 2.0, width: w - thick, height: h - thick };
            ffi::DrawRectangleLinesEx(rect, thick, c)
        };
        return;
    }
    let roundness = (2.0 * (r - thick / 2.0).max(0.5) / w.min(h)).min(1.0);
    unsafe { ffi::DrawRectangleRoundedLinesEx(Rectangle { x, y, width: w, height: h }, roundness, segs(r), thick, c) }
}

pub fn circle(x: f32, y: f32, r: f32, c: Color) {
    // Under a pixel across it reads as nothing but costs a draw call.
    if r <= 0.0 || (quality() > HIGH && r < 0.75) {
        return;
    }
    // Bigger than a sprite can hold crisply, the circle is drawn as one.
    if r >= 1.2 && r <= 28.0 {
        if let Some(tex) = SPRITES.with(|s| s.borrow().dot) {
            quad(tex, x - r, y - r, r * 2.0, r * 2.0, c);
            return;
        }
    }
    drawn(1);
    if quality() == HIGH {
        unsafe { ffi::DrawCircleV(v(x, y), r, c) };
    } else {
        let segments = segs(r * 2.0).max(6);
        unsafe { ffi::DrawCircleSector(v(x, y), r, 0.0, 360.0, segments, c) };
    }
}

/// A ring between two radii, from `a0` to `a1` degrees (0 is right, clockwise on screen).
pub fn ring(x: f32, y: f32, r0: f32, r1: f32, a0: f32, a1: f32, c: Color) {
    if r1 <= r0 || c.a == 0 {
        return;
    }
    drawn(1);
    unsafe { ffi::DrawRing(v(x, y), r0, r1, a0, a1, segs(r1) * 2, c) }
}

pub fn line(x1: f32, y1: f32, x2: f32, y2: f32, thick: f32, c: Color) {
    drawn(1);
    unsafe { ffi::DrawLineEx(v(x1, y1), v(x2, y2), thick, c) }
}

/// A filled triangle in any winding.
pub fn tri(a: (f32, f32), b: (f32, f32), c: (f32, f32), col: Color) {
    let cross = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let (b, c) = if cross > 0.0 { (c, b) } else { (b, c) };
    drawn(1);
    unsafe { ffi::DrawTriangle(v(a.0, a.1), v(b.0, b.1), v(c.0, c.1), col) }
}

/// A closed outline through `pts`. At the higher budgets every edge is a
/// thick line; below that the whole outline is one strip, which is a single
/// draw call and a thinner line.
pub fn poly_line(pts: &[(f32, f32)], thick: f32, c: Color) {
    if pts.len() < 2 || c.a == 0 {
        return;
    }
    if quality() == HIGH || pts.len() > 22 {
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            line(a.0, a.1, b.0, b.1, thick, c);
        }
        return;
    }
    let mut buf = [v(0.0, 0.0); 24];
    for (i, p) in pts.iter().enumerate() {
        buf[i] = v(p.0, p.1);
    }
    buf[pts.len()] = v(pts[0].0, pts[0].1);
    drawn(1);
    unsafe { ffi::DrawLineStrip(buf.as_ptr(), pts.len() as i32 + 1, c) };
}

/// A filled polygon, as a fan from its first point. One draw call rather
/// than one per triangle: a hull is eight of them, and an enemy on a small
/// screen cannot afford eight.
pub fn poly_fill(pts: &[(f32, f32)], c: Color) {
    if pts.len() < 3 || c.a == 0 {
        return;
    }
    // The game's shapes are small; anything longer takes the slow path.
    let mut buf = [v(0.0, 0.0); 24];
    if pts.len() <= buf.len() {
        for (i, p) in pts.iter().enumerate() {
            buf[i] = v(p.0, p.1);
        }
        drawn(1);
        unsafe { ffi::DrawTriangleFan(buf.as_ptr(), pts.len() as i32, c) };
    } else {
        for i in 1..pts.len() - 1 {
            tri(pts[0], pts[i], pts[i + 1], c);
        }
    }
}

/// A soft round light that fades to nothing at `r`.
pub fn glow(x: f32, y: f32, r: f32, c: Color) {
    glow_now(x, y, r, c);
}

fn glow_now(x: f32, y: f32, r: f32, c: Color) {
    if r <= 0.0 || c.a == 0 {
        return;
    }
    if let Some(tex) = SPRITES.with(|s| s.borrow().light) {
        quad(tex, x - r, y - r, r * 2.0, r * 2.0, c);
        return;
    }
    drawn(1);
    unsafe { ffi::DrawCircleGradient(v(x, y), r, c, fade(c, 0.0)) }
}

/// A light held back until the frame's single additive pass.
///
/// Switching blend modes makes the renderer submit the batch it has built, so
/// a `BeginBlendMode`/`EndBlendMode` pair around one glow costs two flushes. A
/// bullet-hell field draws a glow for every bullet: at two hundred bullets that
/// is four hundred flushes a frame, which a small GPU feels as stutter.
/// Collecting them draws the same picture in one pass.
pub fn light(x: f32, y: f32, r: f32, c: Color) {
    if r <= 0.0 || c.a == 0 {
        return;
    }
    let (bx0, by0, bx1, by1) = BOUNDS.with(|b| b.get());
    if x + r < bx0 - 16.0 || x - r > bx1 + 16.0 || y + r < by0 - 16.0 || y - r > by1 + 16.0 {
        return;
    }
    LIGHTS.with(|l| {
        let mut l = l.borrow_mut();
        if l.len() < 512 {
            l.push((x, y, r, c));
        }
    });
}

/// Draws every light collected since the last flush, in one additive pass.
pub fn flush_lights() {
    LIGHTS.with(|l| {
        let mut l = l.borrow_mut();
        if l.is_empty() {
            return;
        }
        PASSES.with(|p| p.set(p.get() + 2));
        unsafe { ffi::BeginBlendMode(ffi::BlendMode::BLEND_ADDITIVE as i32) };
        for &(x, y, r, c) in l.iter() {
            glow_now(x, y, r, c);
        }
        unsafe { ffi::EndBlendMode() };
        l.clear();
    });
}

pub fn grad_v(x: f32, y: f32, w: f32, h: f32, top: Color, bottom: Color) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    drawn(1);
    unsafe { ffi::DrawRectangleGradientEx(Rectangle { x, y, width: w, height: h }, top, bottom, bottom, top) }
}

pub fn grad_h(x: f32, y: f32, w: f32, h: f32, left: Color, right: Color) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    drawn(1);
    unsafe { ffi::DrawRectangleGradientEx(Rectangle { x, y, width: w, height: h }, left, left, right, right) }
}

// ---- Sprites -----------------------------------------------------------
//
// A soft light and a round dot, built once from pixels. Drawing them as
// quads turns a glow or a bullet from a fan of triangles into one textured
// square: the same picture, a fraction of the vertices, which is what a
// handheld's processor feels.

#[derive(Default)]
struct Sprites {
    light: Option<Texture2D>,
    dot: Option<Texture2D>,
    nebula: Option<Texture2D>,
}

thread_local! {
    static SPRITES: RefCell<Sprites> = RefCell::new(Sprites::default());
}

/// Builds the sprites. Call once the window is open; until then, and in
/// tests, the geometric versions are used.
pub fn init() {
    SPRITES.with(|s| {
        let mut s = s.borrow_mut();
        if s.light.is_some() {
            return;
        }
        s.light = Some(texture(&radial(128), 128));
        s.dot = Some(texture(&disc(64), 64));
        s.nebula = Some(texture(&nebula_pixels(256), 256));
    });
}

/// A soft, wide sprite of overlapping cloud lobes, tiled behind the field.
/// Baked once from a few radial falloffs so the sky gains depth for the cost
/// of one textured quad, which is what a handheld can afford.
pub fn nebula_sprite() -> Option<Texture2D> {
    SPRITES.with(|s| s.borrow().nebula)
}

fn nebula_pixels(size: usize) -> Vec<u8> {
    // A handful of lobes at fixed spots, each a soft radial falloff. Their
    // sum is clamped into a gentle alpha: a cloud, not a hard disc.
    let lobes: [(f32, f32, f32); 9] = [
        (0.18, 0.30, 0.34), (0.44, 0.20, 0.30), (0.72, 0.34, 0.36),
        (0.30, 0.62, 0.32), (0.60, 0.70, 0.38), (0.86, 0.62, 0.28),
        (0.10, 0.82, 0.26), (0.50, 0.46, 0.30), (0.80, 0.88, 0.30),
    ];
    let mut out = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let mut a = 0.0f32;
            for (lx, ly, r) in lobes {
                let dx = u - lx;
                let dy = v - ly;
                let d = (dx * dx + dy * dy).sqrt() / r;
                a += (1.0 - d).max(0.0).powi(2);
            }
            // Keep it faint: it is a haze behind the stars, not the picture.
            let alpha = (a * 0.11).min(1.0) * 255.0;
            out.extend_from_slice(&[255, 255, 255, alpha as u8]);
        }
    }
    out
}

fn texture(pixels: &[u8], size: i32) -> Texture2D {
    let mut data = pixels.to_vec();
    let image = Image {
        data: data.as_mut_ptr() as *mut std::ffi::c_void,
        width: size,
        height: size,
        mipmaps: 1,
        format: ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
    };
    unsafe {
        let tex = ffi::LoadTextureFromImage(image);
        ffi::SetTextureFilter(tex, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
        tex
    }
}

/// White, fading to nothing at the rim at the same rate the old gradient
/// did, so a glow looks the same.
fn radial(size: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(size * size * 4);
    let half = (size as f32 - 1.0) / 2.0;
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f32 - half).hypot(y as f32 - half) / half).min(1.0);
            out.extend_from_slice(&[255, 255, 255, ((1.0 - d) * 255.0) as u8]);
        }
    }
    out
}

/// A white disc with a soft edge, so a bullet stays round at any size.
fn disc(size: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(size * size * 4);
    let half = (size as f32 - 1.0) / 2.0;
    for y in 0..size {
        for x in 0..size {
            let d = (x as f32 - half).hypot(y as f32 - half);
            let a = ((half - d) / 1.5).clamp(0.0, 1.0);
            out.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    out
}

/// `tex` filling `(x, y)` with size `(w, h)`, tinted.
fn quad(tex: Texture2D, x: f32, y: f32, w: f32, h: f32, tint: Color) {
    // A sprite entirely off the canvas is a wasted submission: on a handheld
    // the field holds hundreds of bullets and a few are always outside.
    let (bx0, by0, bx1, by1) = BOUNDS.with(|b| b.get());
    if x > bx1 + 16.0 || y > by1 + 16.0 || x + w < bx0 - 16.0 || y + h < by0 - 16.0 {
        return;
    }
    drawn(1);
    unsafe {
        ffi::DrawTexturePro(
            tex,
            Rectangle { x: 0.0, y: 0.0, width: tex.width as f32, height: tex.height as f32 },
            Rectangle { x, y, width: w, height: h },
            v(0.0, 0.0),
            0.0,
            tint,
        )
    };
}

/// Paints the baked nebula sprite over a rectangle, tinted. One textured
/// quad: the cheap way to give the sky a layer of depth on a handheld.
pub fn nebula(x: f32, y: f32, w: f32, h: f32, tint: Color) {
    if let Some(tex) = nebula_sprite() {
        quad(tex, x, y, w, h, tint);
    }
}

/// Draws what `f` draws moved to `(x, y)`, turned by `deg` and scaled.
pub fn transformed(x: f32, y: f32, deg: f32, sx: f32, sy: f32, f: impl FnOnce()) {
    unsafe {
        ffi::rlPushMatrix();
        ffi::rlTranslatef(x, y, 0.0);
        ffi::rlRotatef(deg, 0.0, 0.0, 1.0);
        ffi::rlScalef(sx, sy, 1.0);
    }
    f();
    unsafe { ffi::rlPopMatrix() };
}

/// Draws what `f` draws with additive blending, for light.
pub fn additive(f: impl FnOnce()) {
    PASSES.with(|p| p.set(p.get() + 2));
    unsafe { ffi::BeginBlendMode(ffi::BlendMode::BLEND_ADDITIVE as i32) };
    f();
    unsafe { ffi::EndBlendMode() };
}

// ---- Text --------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

struct Atlas {
    chars: BTreeSet<i32>,
    font: Option<Font>,
    dirty: bool,
}

#[derive(Default)]
struct Fonts {
    px: f32,
    atlases: HashMap<i32, Atlas>,
    /// Gizlet Sans on a device, when the Runtime provides it.
    system: Option<PathBuf>,
    /// The path has been looked for once; a missing file is not a stat a
    /// frame.
    checked: bool,
}

/// The Gizlet Sans file the Runtime offers, if this is a device with a new
/// enough Runtime image. The bundled font is the fallback everywhere else.
fn system_font() -> Option<PathBuf> {
    let dir = std::env::var_os("GIZLET_FONT_DIR")?;
    let path = PathBuf::from(dir).join("GizletSans-Bold.ttf");
    path.is_file().then_some(path)
}

fn load(px: i32, chars: &BTreeSet<i32>, system: Option<&PathBuf>) -> Font {
    let cps: Vec<i32> = chars.iter().copied().collect();
    unsafe {
        let f = match system.and_then(|p| CString::new(p.to_string_lossy().as_bytes()).ok()) {
            Some(path) => ffi::LoadFontEx(path.as_ptr(), px, cps.as_ptr(), cps.len() as i32),
            None => ffi::LoadFontFromMemory(
                c".otf".as_ptr(),
                FONT.as_ptr(),
                FONT.len() as i32,
                px,
                cps.as_ptr(),
                cps.len() as i32,
            ),
        };
        ffi::SetTextureFilter(f.texture, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
        f
    }
}

impl Fonts {
    fn frame(&mut self, px: f32) {
        if !self.checked {
            self.system = system_font();
            self.checked = true;
        }
        // A window that is a fraction of a pixel taller one frame than the
        // next would otherwise unload and re-rasterise every atlas, every
        // frame. Only a real size change is worth rebuilding for.
        let changed = self.px <= 0.0 || (px - self.px).abs() > self.px * 0.06;
        if changed {
            for (_, a) in self.atlases.drain() {
                if let Some(f) = a.font {
                    unsafe { ffi::UnloadFont(f) };
                }
            }
            self.px = px;
            WIDTHS.with(|c| c.borrow_mut().clear());
        }
        let system = self.system.clone();
        for (&size, a) in self.atlases.iter_mut() {
            if a.dirty {
                if let Some(f) = a.font.take() {
                    unsafe { ffi::UnloadFont(f) };
                }
                a.font = Some(load(size, &a.chars, system.as_ref()));
                a.dirty = false;
            }
        }
    }

    /// The font for `size` logical pixels holding `s`'s characters, as far as
    /// it can this frame, with the pixel size it is rasterized at. `whole` is
    /// true when the atlas already holds every character of `s`, so a width
    /// measured against it can be trusted.
    fn get(&mut self, size: f32, s: &str) -> (Font, i32, bool) {
        let px = ((size * self.px / 2.0).round() as i32 * 2).clamp(8, 240);
        let a =
            self.atlases.entry(px).or_insert_with(|| Atlas { chars: (32..127).collect(), font: None, dirty: false });
        let mut whole = a.font.is_some();
        for ch in s.chars() {
            if a.chars.insert(ch as i32) {
                a.dirty = true;
                // A glyph the atlas is missing measures as a gap, so this
                // string's width cannot be remembered yet.
                whole = false;
            }
        }
        // A new atlas loads at once; one that gained characters is rebuilt
        // next frame, since this frame's batch may still use its texture.
        if a.font.is_none() {
            let system = self.system.clone();
            a.font = Some(load(px, &a.chars, system.as_ref()));
            a.dirty = false;
            whole = true;
        }
        (a.font.unwrap(), px, whole)
    }
}

/// The width of `s`, from the cache when it has been measured before. Only
/// a measurement made against a complete atlas is remembered, since a width
/// taken before the glyphs existed is wrong for good.
fn measured(px: i32, s: &str, size: f32, c: &CString, font: Font, whole: bool) -> f32 {
    if whole {
        let known = WIDTHS.with(|w| {
            w.borrow().iter().rev().find(|(at, text, _)| *at == px && text == s).map(|(_, _, w)| *w)
        });
        if let Some(w) = known {
            return w;
        }
    }
    let w = unsafe { ffi::MeasureTextEx(font, c.as_ptr(), size, 0.0).x };
    if whole {
        WIDTHS.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() >= 256 {
                cache.remove(0);
            }
            cache.push((px, s.to_string(), w));
        });
    }
    w
}

pub fn measure(s: &str, size: f32) -> f32 {
    let Ok(c) = CString::new(s) else { return 0.0 };
    FONTS.with(|f| {
        let (font, px, whole) = f.borrow_mut().get(size, s);
        measured(px, s, size, &c, font, whole)
    })
}

/// Draws `s` with its top at `y`. Returns its width.
pub fn text(s: &str, x: f32, y: f32, size: f32, color: Color, align: Align) -> f32 {
    if color.a == 0 || s.is_empty() {
        return 0.0;
    }
    let Ok(c) = CString::new(s) else { return 0.0 };
    FONTS.with(|f| {
        let (font, px, whole) = f.borrow_mut().get(size, s);
        let w = measured(px, s, size, &c, font, whole);
        unsafe {
            let x = match align {
                Align::Left => x,
                Align::Center => x - w / 2.0,
                Align::Right => x - w,
            };
            drawn(1);
            ffi::DrawTextEx(font, c.as_ptr(), v(x, y), size, 0.0, color);
            w
        }
    })
}

/// Text with a soft dark outline, for titles and numbers over busy scenes.
pub fn text_glow(s: &str, x: f32, y: f32, size: f32, color: Color, halo: Color, align: Align) -> f32 {
    // Four passes of the same string are four draws; two still read as a halo.
    let d = (size * 0.06).max(0.8);
    let offsets: &[(f32, f32)] = if quality() == HIGH {
        &[(-d, 0.0), (d, 0.0), (0.0, -d), (0.0, d)]
    } else if quality() == MEDIUM {
        &[(-d, -d), (d, d)]
    } else {
        &[]
    };
    for (dx, dy) in offsets {
        text(s, x + dx, y + dy, size, halo, align);
    }
    text(s, x, y, size, color, align)
}

/// Text in a box `w` wide, broken at spaces (Latin) or between characters
/// (CJK). Returns the height used. The break is remembered, since a long
/// description otherwise measures every prefix of itself each frame.
pub fn text_wrapped(s: &str, x: f32, y: f32, w: f32, size: f32, line_h: f32, color: Color, align: Align) -> f32 {
    let ax = match align {
        Align::Left => x,
        Align::Center => x + w / 2.0,
        Align::Right => x + w,
    };
    // A string whose glyphs the atlas is still missing measures short, so its
    // line breaks would be wrong -- and would stay wrong once cached. Lay it
    // out again next frame, when the atlas has it all.
    let whole = FONTS.with(|f| f.borrow_mut().get(size, s).2);
    let known = if whole {
        LAYOUTS.with(|cache| {
            let cache = cache.borrow();
            let hit = cache.iter().rev().find(|e| e.0 == s && (e.1 - w).abs() < 0.5 && (e.2 - size).abs() < 0.01);
            hit.map(|e| {
                for (i, l) in e.3.iter().enumerate() {
                    text(l, ax, y + i as f32 * line_h, size, color, align);
                }
                e.3.len()
            })
        })
    } else {
        None
    };
    if let Some(n) = known {
        return n as f32 * line_h;
    }
    let lines = wrap_lines(s, w, size);
    for (i, l) in lines.iter().enumerate() {
        text(l, ax, y + i as f32 * line_h, size, color, align);
    }
    let n = lines.len() as f32 * line_h;
    if whole {
        LAYOUTS.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() >= 48 {
                cache.remove(0);
            }
            cache.push((s.to_string(), w, size, lines));
        });
    }
    n
}

fn wrap_lines(s: &str, w: f32, size: f32) -> Vec<String> {
    // The advance of a glyph, as if it filled its box: a CJK ideograph is a
    // square, a Latin letter about half. Estimating it here keeps a line
    // break independent of what the font atlas happens to hold this frame.
    fn advance(c: char, size: f32) -> f32 {
        match c as u32 {
            0x2E80.. => size,
            _ if c == ' ' => size * 0.3,
            _ => size * 0.58,
        }
    }
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut used = 0.0f32;
    for c in s.chars() {
        let a = advance(c, size);
        if used + a > w && !cur.trim().is_empty() {
            lines.push(cur.trim_end().to_string());
            cur = String::new();
            used = 0.0;
            if c == ' ' {
                continue;
            }
        }
        cur.push(c);
        used += a;
    }
    if !cur.trim().is_empty() {
        lines.push(cur.trim_end().to_string());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_stays_in_range() {
        for t in [-1.0, 0.0, 0.25, 0.5, 1.0, 2.0] {
            assert!((0.0..=1.0).contains(&ease_out(t)), "ease_out({t})");
            assert!((0.0..=1.0).contains(&ease_in(t)), "ease_in({t})");
            assert!((0.0..=1.0).contains(&smooth(t)), "smooth({t})");
        }
    }

    #[test]
    fn ease_back_settles_at_one() {
        assert!((ease_back(1.0) - 1.0).abs() < 1e-5);
        assert!(ease_back(0.0).abs() < 1e-5);
    }

    #[test]
    fn approach_closes_the_gap() {
        let mut x = 0.0;
        for _ in 0..240 {
            x = approach(x, 10.0, 8.0, 1.0 / 60.0);
        }
        assert!((x - 10.0).abs() < 0.01, "approach should settle, got {x}");
    }

    #[test]
    fn colours_mix_and_fade() {
        let a = rgb(0x000000);
        let b = rgb(0xFFFFFF);
        let m = mix(a, b, 0.5);
        assert!((m.r as i32 - 127).abs() <= 1);
        assert_eq!(fade(b, 0.5).a, 127);
        assert_eq!(fade(b, 2.0).a, 255, "fade clamps");
    }
}
