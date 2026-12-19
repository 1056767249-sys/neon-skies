//! Everything the game draws, as shapes: the fighters, the enemies, the
//! bullets, the backgrounds and the panels. All of it is original and drawn
//! in code, in a neon style: bright outlines over a dark field, with a soft
//! glow behind the bright parts.

use crate::data::{Gun, Rarity, Ship};
use crate::gfx::{self, fade, mix, rgb, Align};
use crate::levels::{Enemy, Pattern, Sector};
use raylib_sys::Color;

// ---- Palette -----------------------------------------------------------

pub const BG: u32 = 0x07040F;
pub const INK: u32 = 0x0C0A1A;
pub const PANEL: u32 = 0x14102A;
pub const EDGE: u32 = 0x3A2E6E;
pub const TEXT: u32 = 0xE8E4FF;
pub const DIM: u32 = 0x8A84B8;
pub const CYAN: u32 = 0x35E0FF;
pub const MAGENTA: u32 = 0xFF4FD8;
pub const YELLOW: u32 = 0xFFE04A;
pub const GREEN: u32 = 0x7CFF6B;
pub const RED: u32 = 0xFF5A4A;
pub const ORANGE: u32 = 0xFF8A3D;
pub const VIOLET: u32 = 0x9D7BFF;

pub fn rarity_color(r: Rarity) -> Color {
    rgb(r.color())
}

// ---- Background --------------------------------------------------------

/// How many stars the sky holds at full detail. This is also the frame's
/// cost: one small light each, so it stays well under a hundred.
const STAR_COUNT: usize = 48;

/// A star that drifts down the field at its own pace.
#[derive(Clone, Copy)]
struct Star {
    x: f32,
    y: f32,
    /// How fast this one falls, relative to the sky's own scroll.
    speed: f32,
    size: f32,
    tint: u32,
    /// Where this star starts in its twinkle, so the sky does not pulse as one.
    phase: f32,
    /// Twinkles per second: a slow shimmer, not a flicker.
    blink: f32,
}

/// The drifting backdrop: stars, a grid and a sector-tinted haze.
pub struct Backdrop {
    stars: Vec<Star>,
    pub scroll: f32,
    /// Real seconds since launch, for the twinkle. Kept apart from `scroll`
    /// because the twinkle should not speed up with the battle's scroll.
    time: f32,
}

impl Backdrop {
    pub fn new() -> Backdrop {
        // A fixed pattern, so the sky looks the same on every launch.
        let mut stars = Vec::with_capacity(STAR_COUNT);
        let mut seed = 0x9E37_79B9u32;
        for _ in 0..STAR_COUNT {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let a = (seed >> 8) as f32 / (1u32 << 24) as f32;
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let b = (seed >> 8) as f32 / (1u32 << 24) as f32;
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let c = (seed >> 8) as f32 / (1u32 << 24) as f32;
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let d = (seed >> 8) as f32 / (1u32 << 24) as f32;
            stars.push(Star {
                x: a,
                y: b,
                speed: 0.3 + c * 0.7,
                size: 0.6 + c * 1.2,
                tint: if c > 0.7 { CYAN } else if c > 0.4 { MAGENTA } else { TEXT },
                phase: d,
                // One full breath every three to seven seconds.
                blink: 0.15 + d * 0.13,
            });
        }
        Backdrop { stars, scroll: 0.0, time: 0.0 }
    }

    pub fn update(&mut self, dt: f32, speed: f32) {
        self.scroll += dt * speed;
        self.time += dt;
    }

    /// Draws the backdrop across the whole screen, then the field's grid.
    pub fn draw(&self, view: &gfx::View, sector: Sector, flash: f32) {
        let (top, bottom) = sector.sky();
        let accent = sector.accent();
        let quality = gfx::quality();
        gfx::grad_v(0.0, 0.0, view.w, view.h, rgb(top), rgb(bottom));
        // A baked cloud layer gives the empty sky depth without a fan of
        // triangles: one tinted quad, breathing slowly in the sector's hue.
        // It drifts with the same scroll as the stars, but only a little, so
        // it reads as far-distance haze rather than a foreground effect.
        let breath = 0.72 + 0.16 * (self.time * 0.12).sin();
        let drift = (self.scroll * 0.05) % 40.0;
        let cloud = mix(rgb(accent), rgb(sector.sky().1), 0.45);
        gfx::nebula(-30.0, -40.0 + drift, view.w + 60.0, view.h + 80.0, fade(cloud, breath));
        // A soft band of the sector's colour behind the playfield. The sky is
        // what the game looks like, so it stays at every budget: one light is
        // one quad in the frame's single additive pass.
        gfx::light(view.fx + gfx::FIELD_W / 2.0, view.h * 0.42, 260.0, fade(rgb(accent), 0.10 + flash * 0.06));
        // The sky is a slow drift of small lights, not a screen of flicker:
        // each star falls at its own pace and brightens on a long, shallow
        // cycle. A slow device shows fewer of them, never none.
        let stars = match quality {
            gfx::HIGH | gfx::MEDIUM => self.stars.len(),
            _ => 30,
        };
        let t = self.time;
        for s in self.stars.iter().take(stars) {
            // A couple of pixels a second in a menu, a dozen in battle: the
            // field behind the fight, not a warp tunnel through it.
            let y = (s.y + self.scroll * 0.16 * s.speed / view.h).fract() * view.h;
            // A little sideways sway, so the field is not a fixed raster.
            let sway = (t * 0.22 + s.phase * 6.0).sin() * 1.8;
            let x = (s.x * view.w + sway).rem_euclid(view.w);
            // Never off: a slight shimmer, about a fifth of its brightness.
            let twinkle = 0.82 + 0.18 * (t * s.blink * std::f32::consts::TAU + s.phase * std::f32::consts::TAU).sin();
            gfx::circle(x, y, s.size, fade(rgb(s.tint), twinkle));
        }
        // The field itself: a darker strip with a neon grid.
        let fx = view.fx;
        gfx::rect(fx, 0.0, gfx::FIELD_W, view.h, fade(rgb(INK), 0.55));
        let grid = fade(rgb(accent), 0.10);
        // The grid is a couple of dozen lines; a slower device spaces them
        // wider rather than doing without.
        let step = match quality {
            gfx::HIGH => 40.0,
            gfx::MEDIUM => 60.0,
            _ => 80.0,
        };
        // The grid keeps the same slow pace as the sky, so the background
        // reads as one drifting scene rather than a strobe behind the fight.
        let off = (self.scroll * 2.0).rem_euclid(step);
        let mut y = -step + off;
        while y < view.h {
            gfx::line(fx, y, fx + gfx::FIELD_W, y, 1.0, grid);
            y += step;
        }
        let mut x = fx;
        while x <= fx + gfx::FIELD_W {
            gfx::line(x, 0.0, x, view.h, 1.0, grid);
            x += step;
        }
        gfx::line(fx, 0.0, fx, view.h, 2.0, fade(rgb(accent), 0.6));
        gfx::line(fx + gfx::FIELD_W, 0.0, fx + gfx::FIELD_W, view.h, 2.0, fade(rgb(accent), 0.6));
    }
}

// ---- Fighters ----------------------------------------------------------

/// Draws a fighter at `(x, y)`, facing up, `scale` times its own size.
pub fn ship(ship: &Ship, x: f32, y: f32, scale: f32, thrust: f32, hurt: f32) {
    let c = rgb(ship.color);
    let body = mix(rgb(0x10101E), c, 0.25);
    let edge = mix(c, rgb(0xFFFFFF), hurt * 0.8);
    gfx::transformed(x, y, 0.0, scale, scale, || {
        // Engine flare.
        if thrust > 0.0 {
            gfx::additive(|| {
                let f = 9.0 + 5.0 * thrust;
                gfx::tri((-4.0, 11.0), (4.0, 11.0), (0.0, 11.0 + f), fade(rgb(YELLOW), 0.8));
                gfx::tri((-2.5, 11.0), (2.5, 11.0), (0.0, 11.0 + f * 0.6), fade(rgb(0xFFFFFF), 0.9));
            });
        }
        // Each fighter flies a different frame, so a squadron reads at a
        // glance and the hangar's carousel is not ten colours of one shape.
        let (hull, cockpit): (&[(f32, f32)], &[(f32, f32)]) = match ship.id {
            "fan" | "wasp" => (
                &[(0.0, -13.0), (9.0, 4.0), (15.0, 10.0), (4.0, 6.0), (0.0, 10.0), (-4.0, 6.0), (-15.0, 10.0), (-9.0, 4.0)],
                &[(0.0, -8.0), (3.0, -1.0), (0.0, 4.0), (-3.0, -1.0)],
            ),
            "anvil" | "shard" => (
                &[(-8.0, -10.0), (8.0, -10.0), (10.0, 2.0), (7.0, 11.0), (-7.0, 11.0), (-10.0, 2.0)],
                &[(-4.0, -6.0), (4.0, -6.0), (5.0, 3.0), (-5.0, 3.0)],
            ),
            "lance" | "ember" => (
                &[(0.0, -18.0), (3.5, -2.0), (9.0, 3.0), (4.0, 9.0), (0.0, 13.0), (-4.0, 9.0), (-9.0, 3.0), (-3.5, -2.0)],
                &[(0.0, -9.0), (2.2, -1.0), (0.0, 4.0), (-2.2, -1.0)],
            ),
            "halo" | "aurora" => (
                &[(0.0, -12.0), (9.0, -4.0), (8.0, 6.0), (0.0, 11.0), (-8.0, 6.0), (-9.0, -4.0)],
                &[(0.0, -6.0), (3.4, 0.0), (0.0, 6.0), (-3.4, 0.0)],
            ),
            // The second batch: six more silhouettes so the hangar carousel
            // keeps looking like a squadron of different craft.
            "nova" => (
                &[(0.0, -16.0), (7.0, -6.0), (12.0, 8.0), (6.0, 5.0), (0.0, 12.0), (-6.0, 5.0), (-12.0, 8.0), (-7.0, -6.0)],
                &[(0.0, -9.0), (4.0, 0.0), (0.0, 5.0), (-4.0, 0.0)],
            ),
            "specter" => (
                &[(0.0, -20.0), (2.8, -4.0), (7.0, 6.0), (2.0, 4.0), (0.0, 12.0), (-2.0, 4.0), (-7.0, 6.0), (-2.8, -4.0)],
                &[(0.0, -11.0), (1.8, -1.0), (0.0, 4.0), (-1.8, -1.0)],
            ),
            "tempest" => (
                &[(0.0, -12.0), (13.0, 2.0), (9.0, 10.0), (3.0, 5.0), (0.0, 11.0), (-3.0, 5.0), (-9.0, 10.0), (-13.0, 2.0)],
                &[(0.0, -6.0), (4.0, 1.0), (0.0, 5.0), (-4.0, 1.0)],
            ),
            "vanguard" => (
                &[(0.0, -15.0), (5.0, -2.0), (11.0, 4.0), (5.0, 9.0), (0.0, 13.0), (-5.0, 9.0), (-11.0, 4.0), (-5.0, -2.0)],
                &[(0.0, -9.0), (3.0, 0.0), (0.0, 5.0), (-3.0, 0.0)],
            ),
            "obelisk" => (
                &[(-7.0, -12.0), (7.0, -12.0), (12.0, 3.0), (7.0, 12.0), (-7.0, 12.0), (-12.0, 3.0)],
                &[(-4.0, -6.0), (4.0, -6.0), (4.0, 5.0), (-4.0, 5.0)],
            ),
            "zenith" => (
                &[(0.0, -19.0), (4.0, -6.0), (10.0, 7.0), (4.0, 4.0), (0.0, 12.0), (-4.0, 4.0), (-10.0, 7.0), (-4.0, -6.0)],
                &[(0.0, -10.0), (2.4, -1.0), (0.0, 5.0), (-2.4, -1.0)],
            ),
            _ => (
                &[(0.0, -14.0), (6.0, 2.0), (11.0, 10.0), (4.0, 8.0), (0.0, 12.0), (-4.0, 8.0), (-11.0, 10.0), (-6.0, 2.0)],
                &[(0.0, -8.0), (2.6, -1.0), (0.0, 3.0), (-2.6, -1.0)],
            ),
        };
        gfx::poly_fill(hull, body);
        gfx::poly_line(hull, 1.6, edge);
        // Panel lines and a spine highlight: the hull reads as plated metal
        // instead of one flat cut-out. A few segments only, so the cost stays
        // tiny next to the bullets these frames fly through.
        if gfx::effects() {
            let spine = mix(c, rgb(0xFFFFFF), 0.35);
            gfx::line(0.0, hull[0].1 + 3.0, 0.0, 9.0, 1.0, fade(spine, 0.45));
            gfx::line(hull[1].0 * 0.6, hull[1].1 * 0.6, hull[2].0 * 0.6, hull[2].1 * 0.6, 1.0, fade(spine, 0.30));
            gfx::line(-hull[1].0 * 0.6, hull[1].1 * 0.6, -hull[2].0 * 0.6, hull[2].1 * 0.6, 1.0, fade(spine, 0.30));
        }
        // The heavy frames carry their engines on the wings, not the tail.
        if matches!(ship.id, "anvil" | "shard") {
            for dx in [-7.0, 7.0] {
                gfx::rect(dx - 1.6, 6.0, 3.2, 8.0, fade(edge, 0.9));
            }
        }
        if matches!(ship.id, "halo" | "aurora") {
            gfx::ring(0.0, 0.0, 9.0, 10.0, 0.0, 360.0, fade(edge, 0.55));
        }
        gfx::poly_fill(cockpit, fade(rgb(0xFFFFFF), 0.85));
        // Wing lights.
        gfx::circle(hull[2].0, hull[2].1, 1.4, edge);
        gfx::circle(hull[hull.len() - 3].0, hull[hull.len() - 3].1, 1.4, edge);
    });
    // A glow under the hull, so the fighter reads against any background.
    gfx::light(x, y, 26.0 * scale, fade(c, 0.22));
}

/// A fighter seen from the side, for the hangar: larger and with more detail.
pub fn ship_portrait(craft: &Ship, x: f32, y: f32, scale: f32, time: f32) {
    let c = rgb(craft.color);
    gfx::additive(|| {
        gfx::glow(x, y, 70.0 * scale, fade(c, 0.20 + 0.06 * (time * 2.0).sin()));
    });
    ship(craft, x, y, scale, 0.6 + 0.4 * (time * 9.0).sin(), 0.0);
}

// ---- Enemies -----------------------------------------------------------

/// The colour an enemy kind is drawn in.
pub fn enemy_color(kind: Enemy) -> u32 {
    match kind {
        Enemy::Drone => RED,
        Enemy::Weaver => ORANGE,
        Enemy::Turret => VIOLET,
        Enemy::Charger => YELLOW,
        Enemy::Spinner => MAGENTA,
        Enemy::Brute => 0xFF6B6B,
        Enemy::Warden => CYAN,
        Enemy::Splitter => GREEN,
        Enemy::Lancer => 0x7DE3FF,
        Enemy::Bomber => 0xFF7A45,
        Enemy::Hunter => 0xB6FF6B,
        Enemy::Wisp => 0xC9A2FF,
        Enemy::Prism => 0x5CE8FF,
        Enemy::Crawler => 0xC48AFF,
        Enemy::Gyre => 0xFF5C8A,
        Enemy::Falcon => 0xFFE86B,
    }
}

/// Draws an enemy at `(x, y)`. Each kind has its own silhouette.
pub fn enemy(kind: Enemy, x: f32, y: f32, spin: f32, flash: f32, shielded: bool, elite: bool) {
    let base = enemy_color(kind);
    let c = mix(rgb(base), rgb(0xFFFFFF), flash);
    let body = mix(rgb(0x14081E), rgb(base), 0.28);
    let r = kind.radius() * if elite { 1.22 } else { 1.0 };
    if shielded {
        gfx::ring(x, y, r + 5.0, r + 6.5, 0.0, 360.0, fade(rgb(CYAN), 0.7));
    }
    // An elite reads as a target before it fires: a slow gold halo with four
    // turning studs, on top of the same hull as its ordinary cousin.
    if elite {
        gfx::ring(x, y, r + 8.0, r + 10.0, 0.0, 360.0, fade(rgb(YELLOW), 0.85));
        for i in 0..4 {
            let a = i as f32 * std::f32::consts::FRAC_PI_2 + spin * 0.8;
            gfx::circle(x + a.cos() * (r + 9.0), y + a.sin() * (r + 9.0), 2.0, rgb(YELLOW));
        }
    }
    gfx::light(x, y, r * 2.2, fade(c, if elite { 0.28 } else { 0.18 }));
    match kind {
        Enemy::Drone => {
            let pts = [(x, y + r), (x + r * 0.8, y - r * 0.6), (x, y - r * 0.3), (x - r * 0.8, y - r * 0.6)];
            gfx::poly_fill(&pts, body);
            gfx::poly_line(&pts, 1.5, c);
            gfx::circle(x, y + r * 0.1, 2.0, c);
        }
        Enemy::Weaver => {
            gfx::transformed(x, y, (spin * 2.0).sin() * 18.0, 1.0, 1.0, || {
                let pts = [(-r, 0.0), (0.0, -r * 0.8), (r, 0.0), (0.0, r * 0.8)];
                gfx::poly_fill(&pts, body);
                gfx::poly_line(&pts, 1.5, c);
                gfx::line(-r * 0.5, 0.0, r * 0.5, 0.0, 1.2, c);
            });
        }
        Enemy::Turret => {
            gfx::transformed(x, y, spin.to_degrees() * 0.5, 1.0, 1.0, || {
                let n = 6;
                let mut pts = Vec::with_capacity(n);
                for i in 0..n {
                    let a = i as f32 / n as f32 * std::f32::consts::TAU;
                    pts.push((a.cos() * r, a.sin() * r));
                }
                gfx::poly_fill(&pts, body);
                gfx::poly_line(&pts, 1.5, c);
            });
            gfx::circle(x, y, r * 0.35, c);
        }
        Enemy::Charger => {
            let pts = [(x, y + r * 1.3), (x + r * 0.7, y - r * 0.5), (x, y - r * 0.2), (x - r * 0.7, y - r * 0.5)];
            gfx::poly_fill(&pts, body);
            gfx::poly_line(&pts, 1.5, c);
            gfx::line(x, y - r * 0.2, x, y + r * 1.0, 1.2, c);
        }
        Enemy::Spinner => {
            gfx::transformed(x, y, spin.to_degrees() * 3.0, 1.0, 1.0, || {
                for i in 0..4 {
                    let a = i as f32 / 4.0 * std::f32::consts::TAU;
                    gfx::tri((0.0, 0.0), (a.cos() * r * 1.3, a.sin() * r * 1.3), ((a + 0.5).cos() * r * 0.5, (a + 0.5).sin() * r * 0.5), body);
                    gfx::line(0.0, 0.0, a.cos() * r * 1.3, a.sin() * r * 1.3, 1.4, c);
                }
            });
            gfx::circle(x, y, r * 0.3, c);
        }
        Enemy::Brute => {
            let pts = [(x - r, y - r * 0.6), (x + r, y - r * 0.6), (x + r * 0.8, y + r * 0.7), (x - r * 0.8, y + r * 0.7)];
            gfx::poly_fill(&pts, body);
            gfx::poly_line(&pts, 2.0, c);
            gfx::rect(x - r * 0.5, y - r * 0.2, r, r * 0.4, c);
            gfx::circle(x - r * 0.55, y + r * 0.4, 2.2, c);
            gfx::circle(x + r * 0.55, y + r * 0.4, 2.2, c);
        }
        Enemy::Warden => {
            gfx::ring(x, y, r * 0.55, r * 0.8, 0.0, 360.0, c);
            gfx::transformed(x, y, spin.to_degrees(), 1.0, 1.0, || {
                let pts = [(0.0, -r), (r * 0.5, 0.0), (0.0, r), (-r * 0.5, 0.0)];
                gfx::poly_fill(&pts, body);
                gfx::poly_line(&pts, 1.4, c);
            });
        }
        Enemy::Splitter => {
            gfx::circle(x - r * 0.4, y, r * 0.6, body);
            gfx::circle(x + r * 0.4, y, r * 0.6, body);
            gfx::ring(x - r * 0.4, y, r * 0.5, r * 0.62, 0.0, 360.0, c);
            gfx::ring(x + r * 0.4, y, r * 0.5, r * 0.62, 0.0, 360.0, c);
        }
        Enemy::Lancer => {
            // A narrow spear: it points where it is about to dive.
            let pts = [(x, y + r * 1.4), (x + r * 0.55, y), (x + r * 0.9, y - r * 0.75), (x, y - r * 0.25), (x - r * 0.9, y - r * 0.75), (x - r * 0.55, y)];
            gfx::poly_fill(&pts, body);
            gfx::poly_line(&pts, 1.5, c);
            gfx::line(x, y - r * 0.2, x, y + r * 0.9, 1.2, c);
        }
        Enemy::Bomber => {
            gfx::transformed(x, y, spin.to_degrees() * 0.35, 1.0, 1.0, || {
                let mut pts = [(0.0f32, 0.0f32); 8];
                for (i, p) in pts.iter_mut().enumerate() {
                    let a = i as f32 / 8.0 * std::f32::consts::TAU;
                    *p = (a.cos() * r, a.sin() * r);
                }
                gfx::poly_fill(&pts, body);
                gfx::poly_line(&pts, 1.8, c);
            });
            gfx::circle(x, y, r * 0.4, c);
            for i in 0..3 {
                let a = i as f32 / 3.0 * std::f32::consts::TAU + spin * 0.6;
                gfx::circle(x + a.cos() * r * 0.8, y + a.sin() * r * 0.8, 2.2, c);
            }
        }
        Enemy::Hunter => {
            gfx::transformed(x, y, (spin * 0.8).sin() * 22.0, 1.0, 1.0, || {
                let pts = [(0.0, -r), (r * 0.9, r * 0.3), (r * 0.35, r * 0.8), (0.0, r * 0.35), (-r * 0.35, r * 0.8), (-r * 0.9, r * 0.3)];
                gfx::poly_fill(&pts, body);
                gfx::poly_line(&pts, 1.5, c);
                gfx::circle(-r * 0.3, -r * 0.15, 1.8, c);
                gfx::circle(r * 0.3, -r * 0.15, 1.8, c);
            });
        }
        Enemy::Wisp => {
            // A tiny breathing triangle with two trailing sparks.
            let rr = r * (0.88 + 0.12 * (spin * 4.0).sin());
            let pts = [(x, y + rr), (x + rr * 0.75, y - rr * 0.6), (x - rr * 0.75, y - rr * 0.6)];
            gfx::poly_fill(&pts, body);
            gfx::poly_line(&pts, 1.3, c);
            gfx::circle(x, y - rr * 0.1, rr * 0.22, c);
            gfx::circle(x - rr * 0.9, y + rr * 0.6, 1.6, fade(rgb(base), 0.5));
            gfx::circle(x + rr * 0.9, y + rr * 0.6, 1.6, fade(rgb(base), 0.5));
        }
        Enemy::Prism => {
            // Two overlapping diamonds, one counter-rotating: crossing fans.
            gfx::transformed(x, y, spin.to_degrees() * 2.0, 1.0, 1.0, || {
                let pts = [(0.0, -r), (r * 0.7, 0.0), (0.0, r), (-r * 0.7, 0.0)];
                gfx::poly_fill(&pts, body);
                gfx::poly_line(&pts, 1.5, c);
            });
            gfx::transformed(x, y, -spin.to_degrees() * 2.0, 1.0, 1.0, || {
                let pts = [(0.0, -r * 0.72), (r * 0.5, 0.0), (0.0, r * 0.72), (-r * 0.5, 0.0)];
                gfx::poly_line(&pts, 1.2, fade(c, 0.8));
            });
            gfx::circle(x, y, 2.0, rgb(0xFFFFFF));
        }
        Enemy::Crawler => {
            // A low, wide mining crab with three pods along its back.
            gfx::rect(x - r, y - r * 0.35, r * 2.0, r * 0.9, body);
            gfx::rrect_lines(x - r, y - r * 0.35, r * 2.0, r * 0.9, 3.0, 1.5, c);
            for i in 0..3 {
                let px = x + (i as f32 - 1.0) * r * 0.62;
                gfx::circle(px, y - r * 0.2, 2.6, c);
                gfx::line(px, y + r * 0.5, px + (i as f32 - 1.0) * 4.0, y + r, 1.4, fade(c, 0.8));
            }
        }
        Enemy::Gyre => {
            // A heavy disc with two counter-rotating spiral arms.
            gfx::circle(x, y, r * 0.72, body);
            gfx::ring(x, y, r * 0.72, r * 0.82, 0.0, 360.0, c);
            for side in [-1.0f32, 1.0] {
                for i in 0..3 {
                    let a = spin * side * 2.2 + i as f32 / 3.0 * std::f32::consts::TAU;
                    let rr = r * (0.4 + 0.5 * i as f32 / 3.0);
                    gfx::circle(x + a.cos() * rr, y + a.sin() * rr, 2.4, c);
                }
            }
            gfx::circle(x, y, r * 0.22, fade(rgb(0xFFFFFF), 0.9));
        }
        Enemy::Falcon => {
            // A sleek delta with swept-back wings and two eyes.
            gfx::transformed(x, y, (spin * 0.6).sin() * 28.0, 1.0, 1.0, || {
                let pts = [
                    (0.0, -r * 1.2), (r * 0.35, -r * 0.2), (r * 1.1, r * 0.6),
                    (r * 0.3, r * 0.35), (0.0, r * 0.7), (-r * 0.3, r * 0.35),
                    (-r * 1.1, r * 0.6), (-r * 0.35, -r * 0.2),
                ];
                gfx::poly_fill(&pts, body);
                gfx::poly_line(&pts, 1.5, c);
                gfx::circle(-r * 0.28, -r * 0.3, 1.6, c);
                gfx::circle(r * 0.28, -r * 0.3, 1.6, c);
            });
        }
    }
}

/// The boss: a large core with rotating arms. Each sector fields a different
/// body, so the fourth boss is not the first one in another colour.
pub fn boss(x: f32, y: f32, radius: f32, spin: f32, flash: f32, phase: u32, accent: u32, time: f32, shape: u32) {
    let c = mix(rgb(accent), rgb(0xFFFFFF), flash);
    let body = mix(rgb(0x16082A), rgb(accent), 0.3);
    gfx::light(x, y, radius * 3.0, fade(c, 0.20 + 0.05 * (time * 3.0).sin()));
    match shape {
        // The warden: a spiked core on radial arms.
        1 => {
            let arms = 6 + phase * 2;
            gfx::transformed(x, y, spin.to_degrees() * 40.0, 1.0, 1.0, || {
                for i in 0..arms {
                    let a = i as f32 / arms as f32 * std::f32::consts::TAU;
                    let (ax, ay) = (a.cos() * radius * 1.5, a.sin() * radius * 1.5);
                    gfx::line(0.0, 0.0, ax, ay, 3.0, fade(c, 0.8));
                    gfx::circle(ax, ay, 4.5, c);
                }
            });
            polygon(x, y, 8, radius, spin, body, c, 2.4);
        }
        // The twin: two lobes joined by a bar, firing from either side.
        2 => {
            let lobe = radius * 0.62;
            let dx = radius * 0.82;
            gfx::rect(x - dx, y - lobe * 0.35, dx * 2.0, lobe * 0.7, body);
            gfx::rect(x - dx, y - lobe * 0.35, dx * 2.0, 2.0, fade(c, 0.8));
            for side in [-1.0, 1.0] {
                let cx = x + side * dx;
                gfx::circle(cx, y, lobe, body);
                gfx::ring(cx, y, lobe, lobe + 2.4, 0.0, 360.0, c);
                gfx::ring(cx, y, lobe * 0.4, lobe * 0.55, 0.0, 360.0, fade(c, 0.9));
                let a = spin * 2.0 + side;
                gfx::circle(cx + a.cos() * lobe * 1.2, y + a.sin() * lobe * 1.2, 5.0, c);
            }
            gfx::circle(x, y, radius * 0.22, fade(rgb(0xFFFFFF), 0.9));
        }
        // The ring: a hollow wheel with pods running around it.
        3 => {
            gfx::ring(x, y, radius * 0.78, radius * 1.02, 0.0, 360.0, c);
            gfx::ring(x, y, radius * 0.4, radius * 0.5, 0.0, 360.0, fade(c, 0.8));
            let pods = 5 + phase;
            for i in 0..pods {
                let a = spin * 1.4 + i as f32 / pods as f32 * std::f32::consts::TAU;
                gfx::circle(x + a.cos() * radius * 0.9, y + a.sin() * radius * 0.9, 6.0, c);
            }
            gfx::circle(x, y, radius * 0.18, fade(rgb(0xFFFFFF), 0.9));
        }
        // The spider: a hex body on eight legs.
        4 => {
            polygon(x, y, 6, radius * 0.72, spin, body, c, 2.4);
            let legs = 8;
            for i in 0..legs {
                let a = spin * 0.6 + i as f32 / legs as f32 * std::f32::consts::TAU;
                let knee = (a.cos() * radius * 0.9, a.sin() * radius * 0.9);
                let tip = (a.cos() * radius * 1.5, a.sin() * radius * 1.5);
                gfx::line(x, y, x + knee.0, y + knee.1, 3.0, fade(c, 0.85));
                gfx::line(x + knee.0, y + knee.1, x + tip.0, y + tip.1, 2.0, fade(c, 0.7));
                gfx::circle(x + tip.0, y + tip.1, 3.4, c);
            }
            gfx::ring(x, y, radius * 0.24, radius * 0.34, 0.0, 360.0, fade(c, 0.9));
        }
        // The final core: nested shells, counter-rotating.
        _ => {
            polygon(x, y, 6, radius, spin, body, c, 2.6);
            gfx::transformed(x, y, -spin.to_degrees() * 60.0, 1.0, 1.0, || {
                let r = radius * 0.62;
                let pts = [(-r, -r), (r, -r), (r, r), (-r, r)];
                gfx::poly_line(&pts, 2.2, fade(c, 0.85));
            });
            for i in 0..6 {
                let a = spin * 2.0 + i as f32 / 6.0 * std::f32::consts::TAU;
                gfx::line(x, y, x + a.cos() * radius * 1.45, y + a.sin() * radius * 1.45, 2.0, fade(c, 0.55));
            }
            gfx::ring(x, y, radius * 0.2, radius * 0.3, 0.0, 360.0, c);
            gfx::circle(x, y, radius * 0.12, fade(rgb(0xFFFFFF), 0.95));
        }
    }
}

/// A regular polygon of `n` sides, filled and outlined.
fn polygon(x: f32, y: f32, n: u32, radius: f32, spin: f32, body: Color, edge: Color, thick: f32) {
    let mut pts = Vec::with_capacity(n as usize);
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU + spin;
        pts.push((x + a.cos() * radius, y + a.sin() * radius));
    }
    gfx::poly_fill(&pts, body);
    gfx::poly_line(&pts, thick, edge);
}

// ---- Bullets -----------------------------------------------------------

/// A player shot. Each gun's shots look different, so the field reads at a
/// glance.
pub fn shot(gun: Gun, x: f32, y: f32, vx: f32, vy: f32, crit: bool, side: bool) {
    let c = if crit { rgb(YELLOW) } else { rgb(CYAN) };
    let angle = vy.atan2(vx);
    if side {
        gfx::circle(x, y, 3.2, fade(rgb(GREEN), 0.95));
        gfx::circle(x, y, 1.6, rgb(0xFFFFFF));
        return;
    }
    match gun {
        Gun::Twin | Gun::Pierce | Gun::Needle => {
            gfx::transformed(x, y, angle.to_degrees() + 90.0, 1.0, 1.0, || {
                gfx::rect(-1.2, -7.0, 2.4, 14.0, c);
                gfx::rect(-0.6, -7.0, 1.2, 14.0, fade(rgb(0xFFFFFF), 0.9));
            });
        }
        Gun::Spread | Gun::Arc => {
            gfx::circle(x, y, 3.4, c);
            gfx::circle(x, y, 1.7, rgb(0xFFFFFF));
        }
        Gun::Cannon | Gun::Burst => {
            gfx::light(x, y, 9.0, fade(rgb(ORANGE), 0.6));
            gfx::circle(x, y, 5.0, rgb(ORANGE));
            gfx::circle(x, y, 2.6, rgb(0xFFFFFF));
        }
        Gun::Beam => {
            gfx::rect(x - 2.0, y - 12.0, 4.0, 24.0, fade(c, 0.85));
            gfx::rect(x - 0.8, y - 12.0, 1.6, 24.0, rgb(0xFFFFFF));
        }
        Gun::Seeker => {
            gfx::transformed(x, y, angle.to_degrees() + 90.0, 1.0, 1.0, || {
                let pts = [(0.0, -6.0), (3.5, 4.0), (0.0, 2.0), (-3.5, 4.0)];
                gfx::poly_fill(&pts, rgb(MAGENTA));
                gfx::poly_line(&pts, 1.0, rgb(0xFFFFFF));
            });
        }
        Gun::Ring => {
            gfx::ring(x, y, 3.0, 4.6, 0.0, 360.0, c);
            gfx::circle(x, y, 1.4, rgb(0xFFFFFF));
        }
    }
}

/// An enemy bullet. The kind decides the colour and shape, so the player
/// can tell a slow orb from a fast needle.
pub fn bullet(kind: crate::game::BulletKind, x: f32, y: f32, radius: f32, age: f32) {
    use crate::game::BulletKind as B;
    let (core, edge) = match kind {
        B::Orb => (rgb(0xFF7BF0), rgb(MAGENTA)),
        B::Needle => (rgb(0xFFFFFF), rgb(YELLOW)),
        B::Heavy => (rgb(0xFFB08A), rgb(ORANGE)),
        B::Ring => (rgb(0xB8A8FF), rgb(VIOLET)),
        B::Curve => (rgb(0x8CFFE0), rgb(GREEN)),
        B::Diamond => (rgb(0xFFD9A0), rgb(YELLOW)),
        B::Star => (rgb(0xC8B6FF), rgb(VIOLET)),
    };
    let pulse = 0.85 + 0.15 * (age * 14.0).sin();
    gfx::light(x, y, radius * 2.6, fade(edge, 0.35 * pulse));
    match kind {
        B::Needle => {
            gfx::circle(x, y, radius * 0.8, core);
            gfx::ring(x, y, radius * 0.8, radius * 1.1, 0.0, 360.0, edge);
        }
        B::Heavy => {
            gfx::circle(x, y, radius, edge);
            gfx::circle(x, y, radius * 0.6, core);
            gfx::ring(x, y, radius * 1.15, radius * 1.4, 0.0, 360.0, fade(edge, 0.6));
        }
        B::Ring => {
            gfx::ring(x, y, radius * 0.55, radius * 1.05, 0.0, 360.0, edge);
            gfx::circle(x, y, radius * 0.35, core);
        }
        B::Diamond => {
            let r = radius * 1.15;
            let a = age * 3.0;
            gfx::transformed(x, y, a.to_degrees(), 1.0, 1.0, || {
                let pts = [(0.0, -r), (r * 0.8, 0.0), (0.0, r), (-r * 0.8, 0.0)];
                gfx::poly_fill(&pts, edge);
                let inner = [(0.0, -r * 0.5), (r * 0.38, 0.0), (0.0, r * 0.5), (-r * 0.38, 0.0)];
                gfx::poly_fill(&inner, core);
            });
        }
        B::Star => {
            let r = radius * 1.25;
            let mut pts = [(0.0f32, 0.0f32); 8];
            for (i, p) in pts.iter_mut().enumerate() {
                let a = age * 2.0 + i as f32 / 8.0 * std::f32::consts::TAU;
                let d = if i % 2 == 0 { r } else { r * 0.42 };
                *p = (x + a.cos() * d, y + a.sin() * d);
            }
            gfx::poly_fill(&pts, edge);
            gfx::circle(x, y, radius * 0.3, core);
        }
        _ => {
            gfx::circle(x, y, radius, edge);
            gfx::circle(x, y, radius * 0.55, core);
        }
    }
}

/// A piece of loot on the field.
pub fn pickup(x: f32, y: f32, loot: crate::game::Loot, age: f32) {
    use crate::game::Loot;
    let bob = (age * 4.0).sin() * 1.5;
    match loot {
        Loot::Shard(_) => {
            gfx::light(x, y + bob, 8.0, fade(rgb(CYAN), 0.4));
            gfx::transformed(x, y + bob, age * 120.0, 1.0, 1.0, || {
                let pts = [(0.0, -4.5), (3.2, 0.0), (0.0, 4.5), (-3.2, 0.0)];
                gfx::poly_fill(&pts, rgb(CYAN));
                gfx::poly_line(&pts, 1.0, rgb(0xFFFFFF));
            });
        }
        Loot::Module(m) => {
            let c = rarity_color(m.rarity);
            gfx::light(x, y + bob, 16.0, fade(c, 0.5));
            gfx::rrect(x - 7.0, y - 7.0 + bob, 14.0, 14.0, 3.0, mix(rgb(INK), c, 0.4));
            gfx::rrect_lines(x - 7.0, y - 7.0 + bob, 14.0, 14.0, 3.0, 1.6, c);
            gfx::circle(x, y + bob, 2.6, rgb(0xFFFFFF));
        }
        Loot::Repair => {
            gfx::circle(x, y + bob, 7.0, fade(rgb(GREEN), 0.9));
            gfx::rect(x - 4.5, y - 1.4 + bob, 9.0, 2.8, rgb(0xFFFFFF));
            gfx::rect(x - 1.4, y - 4.5 + bob, 2.8, 9.0, rgb(0xFFFFFF));
        }
        Loot::Bomb => {
            gfx::circle(x, y + bob, 7.0, rgb(ORANGE));
            gfx::ring(x, y + bob, 7.0, 9.0, 0.0, 360.0, fade(rgb(YELLOW), 0.8));
            gfx::circle(x, y + bob, 2.5, rgb(0xFFFFFF));
        }
    }
}

// ---- Panels and widgets ------------------------------------------------

/// A panel: a dark plate with a neon edge.
pub fn panel(x: f32, y: f32, w: f32, h: f32, accent: u32, alpha: f32) {
    gfx::rrect(x, y, w, h, 8.0, fade(rgb(PANEL), 0.92 * alpha));
    gfx::rrect_lines(x, y, w, h, 8.0, 1.6, fade(rgb(accent), 0.75 * alpha));
}

/// A button, highlighted when it has the focus.
pub fn button(x: f32, y: f32, w: f32, h: f32, label: &str, focused: bool, accent: u32, size: f32) {
    let a = rgb(accent);
    if focused {
        gfx::light(x + w / 2.0, y + h / 2.0, w * 0.55, fade(a, 0.16));
        // The halo sits under the plate, as it did when it was drawn here.
        gfx::flush_lights();
        gfx::rrect(x, y, w, h, 8.0, fade(mix(rgb(PANEL), a, 0.28), 0.95));
        gfx::rrect_lines(x, y, w, h, 8.0, 2.2, a);
    } else {
        gfx::rrect(x, y, w, h, 8.0, fade(rgb(PANEL), 0.85));
        gfx::rrect_lines(x, y, w, h, 8.0, 1.2, fade(rgb(EDGE), 0.9));
    }
    let color = if focused { rgb(0xFFFFFF) } else { rgb(TEXT) };
    let ty = y + (h - size) / 2.0 - size * 0.08;
    gfx::text(label, x + w / 2.0, ty, size, color, Align::Center);
}

/// A row of pips, filled up to `value` out of `max`.
pub fn pips(x: f32, y: f32, value: i32, max: i32, color: u32, size: f32, gap: f32) {
    for i in 0..max.max(0) {
        let px = x + i as f32 * (size + gap);
        if i < value {
            gfx::rrect(px, y, size, size, 2.0, rgb(color));
            gfx::rrect_lines(px, y, size, size, 2.0, 1.0, fade(rgb(0xFFFFFF), 0.7));
        } else {
            gfx::rrect(px, y, size, size, 2.0, fade(rgb(color), 0.16));
            gfx::rrect_lines(px, y, size, size, 2.0, 1.0, fade(rgb(color), 0.45));
        }
    }
}

/// A horizontal bar, `t` from 0 to 1.
pub fn bar(x: f32, y: f32, w: f32, h: f32, t: f32, color: u32, back: u32) {
    let t = t.clamp(0.0, 1.0);
    gfx::rrect(x, y, w, h, h / 2.0, fade(rgb(back), 0.9));
    if t > 0.0 {
        gfx::rrect(x, y, (w * t).max(h), h, h / 2.0, rgb(color));
        gfx::rrect(x, y, (w * t).max(h), h * 0.45, h / 4.0, fade(rgb(0xFFFFFF), 0.25));
    }
    gfx::rrect_lines(x, y, w, h, h / 2.0, 1.0, fade(rgb(color), 0.7));
}

/// The game's title, drawn with a neon glow.
pub fn logo(x: f32, y: f32, size: f32, time: f32, sub: &str) {
    let flicker = 0.9 + 0.1 * (time * 7.0).sin();
    gfx::additive(|| {
        gfx::glow(x, y + size * 0.5, size * 2.6, fade(rgb(MAGENTA), 0.16 * flicker));
    });
    gfx::text_glow("NEON SKIES", x, y, size, rgb(0xFFFFFF), fade(rgb(MAGENTA), 0.9), Align::Center);
    gfx::text(sub, x, y + size * 1.15, size * 0.42, fade(rgb(CYAN), 0.95), Align::Center);
}

/// A small icon for a weapon slot, drawn from its slot.
pub fn slot_icon(slot: crate::data::Slot, x: f32, y: f32, color: u32) {
    let c = rgb(color);
    match slot {
        crate::data::Slot::Main => {
            gfx::rect(x - 1.5, y - 6.0, 3.0, 12.0, c);
            gfx::rect(x - 4.0, y - 2.0, 8.0, 3.0, c);
        }
        crate::data::Slot::Side => {
            // Two small wings: the slot holds a pair, not one big thing.
            for dx in [-4.5, 4.5] {
                gfx::tri((x + dx, y - 6.0), (x + dx + 3.6, y + 5.0), (x + dx - 3.6, y + 5.0), c);
            }
        }
        crate::data::Slot::Shield => {
            let pts = [(0.0, -6.0), (5.5, -3.0), (4.0, 4.0), (0.0, 7.0), (-4.0, 4.0), (-5.5, -3.0)];
            gfx::transformed(x, y, 0.0, 1.0, 1.0, || gfx::poly_line(&pts, 1.6, c));
        }
        crate::data::Slot::Engine => {
            gfx::tri((x - 4.0, y - 5.0), (x + 4.0, y - 5.0), (x, y + 7.0), c);
        }
    }
}

/// The pattern an enemy fires, as a small diagram for the codex.
pub fn pattern_icon(pattern: Pattern, x: f32, y: f32, color: u32) {
    let c = rgb(color);
    match pattern {
        Pattern::Aimed => {
            gfx::circle(x, y, 2.5, c);
            gfx::line(x, y, x, y + 9.0, 1.5, c);
        }
        Pattern::Fan => {
            for i in 0..3 {
                let a = std::f32::consts::FRAC_PI_2 + (i as f32 - 1.0) * 0.45;
                gfx::line(x, y - 4.0, x + a.cos() * 12.0, y - 4.0 + a.sin() * 12.0, 1.4, c);
            }
        }
        Pattern::Ring | Pattern::Spiral => {
            gfx::ring(x, y, 6.0, 7.5, 0.0, 360.0, c);
            if pattern == Pattern::Spiral {
                gfx::circle(x + 6.5, y, 2.0, c);
            }
        }
        Pattern::Column => {
            for i in 0..3 {
                gfx::rect(x - 1.0 + i as f32 * 0.0, y - 8.0 + i as f32 * 6.0, 2.0, 4.0, c);
            }
        }
        Pattern::Curve => {
            gfx::circle(x - 5.0, y - 4.0, 2.2, c);
            gfx::circle(x, y + 1.0, 2.2, c);
            gfx::circle(x + 5.0, y + 5.0, 2.2, c);
        }
        Pattern::Lance => {
            gfx::line(x, y - 9.0, x, y + 9.0, 2.0, c);
        }
        Pattern::Orb => {
            gfx::circle(x, y, 5.0, c);
            gfx::ring(x, y, 7.5, 8.5, 0.0, 360.0, fade(c, 0.6));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::SHIPS;

    #[test]
    fn the_palette_is_dark_with_bright_accents() {
        // The background must stay dark so the neon reads.
        for c in [BG, INK, PANEL] {
            let col = rgb(c);
            assert!(col.r < 60 && col.g < 60 && col.b < 70, "{c:#x} is too bright for a background");
        }
        // The accents must be bright enough to stand out.
        for c in [CYAN, MAGENTA, YELLOW, GREEN, RED, ORANGE, VIOLET] {
            let col = rgb(c);
            assert!(col.r as u32 + col.g as u32 + col.b as u32 > 300, "{c:#x} is too dull for an accent");
        }
    }

    #[test]
    fn every_fighter_has_its_own_colour() {
        let mut seen = std::collections::BTreeSet::new();
        for s in SHIPS.iter() {
            assert!(seen.insert(s.color), "{} shares a colour", s.id);
        }
    }

    #[test]
    fn the_backdrop_has_stars_and_scrolls() {
        let mut b = Backdrop::new();
        assert_eq!(b.stars.len(), STAR_COUNT);
        let before = b.scroll;
        b.update(1.0, 60.0);
        assert!(b.scroll > before);
        // The stars stay inside the unit square, so they tile forever.
        for s in &b.stars {
            assert!((0.0..1.0).contains(&s.x) && (0.0..1.0).contains(&s.y));
            assert!(s.speed > 0.0 && s.size > 0.0);
            assert!((0.0..1.0).contains(&s.phase));
            // A slow shimmer: one breath every few seconds, never a flicker.
            assert!((0.1..0.3).contains(&s.blink), "{} twinkles too fast", s.blink);
        }
    }

    /// The sky must drift, and must drift slowly: a star crossing the screen
    /// in under a minute would read as a warp effect, not a background.
    #[test]
    fn the_sky_drifts_slowly() {
        let mut b = Backdrop::new();
        // A second at the battle's scroll speed.
        b.update(1.0, 90.0);
        let h = 480.0;
        for s in &b.stars {
            let px_per_s = 90.0 * 0.16 * s.speed;
            assert!(px_per_s > 1.0, "{} px/s is standing still", px_per_s);
            assert!(px_per_s < 30.0, "{} px/s is streaking", px_per_s);
            assert!(h / px_per_s > 10.0, "a star crosses in {} s", h / px_per_s);
        }
    }

    #[test]
    fn every_sector_has_a_sky_and_an_accent() {
        for sector in Sector::ALL {
            let (top, bottom) = sector.sky();
            assert_ne!(top, bottom, "{sector:?} needs a gradient");
            assert!(sector.accent() > 0);
        }
    }

    #[test]
    fn rarities_get_distinct_colours() {
        let mut seen = std::collections::BTreeSet::new();
        for r in Rarity::ALL {
            assert!(seen.insert(r.color()));
        }
    }
}
