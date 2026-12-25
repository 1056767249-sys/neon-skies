//! Everything the game draws, as shapes: the fighters, the enemies, the
//! bullets, the backgrounds and the panels. All of it is original and drawn
//! in code, in a neon style: bright outlines over a dark field, with a soft
//! glow behind the bright parts.

use crate::data::{Gun, Rarity, Ship};
use crate::gfx::{self, fade, mix, rgb, Align};
use crate::levels::{Enemy, Pattern, Sector};
use raylib_sys::Color;

// ---- Palette -----------------------------------------------------------

pub const BG: u32 = 0x02020A;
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

/// A repeatable 0..1 value for background details, so nothing flickers.
fn backdrop_hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    (x & 0xFF_FFFF) as f32 / 16_777_216.0
}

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

    /// Draws a black void with slow neon light animation, then the drifting
    /// grid. Everything except the one soft glow uses ordinary strokes, so
    /// the backdrop adds no blend passes to the frame.
    pub fn draw(&self, view: &gfx::View, sector: Sector, flash: f32) {
        let accent = sector.accent();
        let quality = gfx::quality();
        let t = self.time;
        let cx = view.w / 2.0;
        let cy = view.h * 0.45;

        // Deep black, with the faintest sector-coloured glow at the foot so
        // the horizon still reads without washing out the black.
        gfx::rect(0.0, 0.0, view.w, view.h, rgb(0x02020A));
        gfx::grad_v(0.0, view.h * 0.62, view.w, view.h * 0.38, fade(rgb(0x02020A), 0.0), fade(rgb(accent), 0.07));
        // One soft sector light, collected into the frame's single additive
        // pass; it blooms on black without a coloured sky behind it.
        gfx::light(cx, view.h * 0.42, 260.0, fade(rgb(accent), 0.12 + flash * 0.06));

        // Slow neon energy ribbons: three sine waves drifting and undulating
        // in the sector's hue, cyan and magenta. Few segments keep it cheap.
        let segs = match quality {
            gfx::HIGH => 10,
            gfx::MEDIUM => 8,
            _ => 5,
        };
        let ribbons = if quality == gfx::LOW { 2 } else { 3 };
        let colors = [accent, CYAN, MAGENTA];
        for i in 0..ribbons {
            let base_y = view.h * (0.22 + i as f32 * 0.27);
            let phase = t * (0.24 + i as f32 * 0.07) + self.scroll * 0.006;
            let amp = 14.0 + i as f32 * 5.0;
            let col = fade(rgb(colors[i]), 0.22 + 0.06 * (t * 0.5 + i as f32).sin());
            let dx = view.w / segs as f32;
            let mut px = 0.0;
            let mut py = base_y + (phase * 1.3).sin() * amp;
            for k in 1..=segs {
                let x = k as f32 * dx;
                let y = base_y + (x / view.w * std::f32::consts::TAU * 1.5 + phase).sin() * amp;
                gfx::line(px, py, x, y, 1.6, col);
                px = x;
                py = y;
            }
        }

        // Slow counter-rotating radar arcs: a geometric neon motif behind the
        // fight, thin and low-alpha so bullets always read in front of it.
        let radius = view.w.min(view.h) * 0.36;
        let spin = (t * 8.0).rem_euclid(360.0);
        let arc = fade(rgb(accent), 0.26);
        let arc2 = fade(rgb(CYAN), 0.20);
        gfx::ring(cx, cy, radius, radius + 1.8, spin, spin + 58.0, arc);
        gfx::ring(cx, cy, radius, radius + 1.8, spin + 180.0, spin + 238.0, arc);
        gfx::ring(cx, cy, radius * 0.68, radius * 0.68 + 1.5, 360.0 - spin * 0.7, 420.0 - spin * 0.7, arc2);
        gfx::ring(cx, cy, radius * 0.68, radius * 0.68 + 1.5, 180.0 - spin * 0.7, 240.0 - spin * 0.7, arc2);

        // A slow drift of small neon lights, with a shallow twinkle.
        let stars = match quality {
            gfx::HIGH | gfx::MEDIUM => self.stars.len(),
            _ => 30,
        };
        for s in self.stars.iter().take(stars) {
            let y = (s.y + self.scroll * 0.16 * s.speed / view.h).fract() * view.h;
            let sway = (t * 0.22 + s.phase * 6.0).sin() * 1.8;
            let x = (s.x * view.w + sway).rem_euclid(view.w);
            let twinkle = 0.78 + 0.22 * (t * s.blink * std::f32::consts::TAU + s.phase * std::f32::consts::TAU).sin();
            gfx::circle(x, y, s.size, fade(rgb(s.tint), twinkle));
        }

        // A handful of slow vertical data streaks, like distant neon traffic.
        if quality != gfx::LOW {
            for i in 0..6u32 {
                let h = backdrop_hash(i * 13 + 5);
                let x = (0.04 + h * 0.92) * view.w;
                let y = (h + self.scroll * 0.0009 * (0.6 + backdrop_hash(i + 31))).fract() * (view.h + 30.0) - 15.0;
                let len = 8.0 + backdrop_hash(i * 7 + 3) * 12.0;
                let col = if i % 2 == 0 { accent } else { CYAN };
                gfx::line(x, y, x, y + len, 1.4, fade(rgb(col), 0.35));
            }
        }

        // The drifting neon grid, subtle over the black void.
        let grid = fade(rgb(accent), 0.09 + 0.02 * (t * 0.6).sin());
        let step = match quality {
            gfx::HIGH => 56.0,
            gfx::MEDIUM => 72.0,
            _ => 96.0,
        };
        let off = (self.scroll * 2.0).rem_euclid(step);
        let mut y = -step + off;
        while y < view.h {
            gfx::line(0.0, y, view.w, y, 1.0, grid);
            y += step;
        }
        let mut x = 0.0;
        while x <= view.w {
            gfx::line(x, 0.0, x, view.h, 1.0, grid);
            x += step;
        }
        gfx::line(0.0, 0.0, 0.0, view.h, 2.0, fade(rgb(accent), 0.5));
        gfx::line(view.w, 0.0, view.w, view.h, 2.0, fade(rgb(accent), 0.5));
    }
}

// ---- Fighters ----------------------------------------------------------

/// One fighter frame, in local units with the nose up. Each of the sixteen
/// borrows a real stealth layout — canards, canted twin tails, a faceted
/// diamond delta, a flying wing, a lambda wing — so the hangar reads as a
/// squadron of different aircraft, not one shape in sixteen colours.
struct Frame {
    hull: &'static [(f32, f32)],
    cockpit: &'static [(f32, f32)],
    /// Canted twin tails: root (x, y) and tip (x, y), mirrored across x.
    tails: Option<(f32, f32, f32, f32)>,
    /// Forward canards: root (x, y) and tip (x, y), mirrored across x.
    canards: Option<(f32, f32, f32, f32)>,
    /// Intake shoulder (x, y) for the DSI bump, mirrored.
    intake: Option<(f32, f32)>,
    /// Outlet centre (x, y) of the left engine; x = 0 for a single engine.
    engines: (f32, f32),
    /// Navigation light (x, y), mirrored.
    light: (f32, f32),
}

fn frame(id: &str) -> Frame {
    match id {
        // Pulse: a conventional single-engine stealth fighter — trapezoid
        // wing, canted tails, DSI intakes.
        "pulse" => Frame {
            hull: &[(0.0, -19.0), (2.4, -13.0), (4.4, -6.0), (5.2, -2.0), (13.5, 3.0), (13.0, 8.0), (6.0, 9.0), (4.2, 12.0), (-4.2, 12.0), (-6.0, 9.0), (-13.0, 8.0), (-13.5, 3.0), (-5.2, -2.0), (-4.4, -6.0), (-2.4, -13.0)],
            cockpit: &[(0.0, -11.5), (2.0, -8.0), (0.0, -4.0), (-2.0, -8.0)],
            tails: Some((4.0, 4.5, 7.2, 10.5)),
            canards: None,
            intake: Some((4.2, -4.5)),
            engines: (0.0, 12.5),
            light: (13.2, 7.4),
        },
        // Fan: the canard-delta heavy — a long forebody, forward canards,
        // swept delta and twin engines.
        "fan" => Frame {
            hull: &[(0.0, -20.0), (2.2, -13.0), (3.8, -6.0), (13.5, 4.0), (12.5, 8.0), (5.0, 9.5), (4.0, 12.5), (-4.0, 12.5), (-5.0, 9.5), (-12.5, 8.0), (-13.5, 4.0), (-3.8, -6.0), (-2.2, -13.0)],
            cockpit: &[(0.0, -12.0), (1.9, -8.0), (0.0, -4.0), (-1.9, -8.0)],
            tails: Some((4.2, 4.5, 7.4, 11.0)),
            canards: Some((3.0, -6.5, 8.5, -2.5)),
            intake: Some((3.6, -4.5)),
            engines: (2.0, 12.8),
            light: (12.8, 7.4),
        },
        // Anvil: the faceted strike fighter — every edge a hard angle and
        // a V tail, the heaviest frame in the first three.
        "anvil" => Frame {
            hull: &[(0.0, -17.0), (3.2, -9.0), (10.5, 1.0), (12.0, 6.5), (4.5, 10.5), (2.6, 12.5), (-2.6, 12.5), (-4.5, 10.5), (-12.0, 6.5), (-10.5, 1.0), (-3.2, -9.0)],
            cockpit: &[(0.0, -9.5), (1.8, -6.0), (0.0, -3.0), (-1.8, -6.0)],
            tails: Some((4.0, 5.0, 8.6, 10.5)),
            canards: None,
            intake: None,
            engines: (2.4, 12.8),
            light: (11.6, 6.0),
        },
        // Lance: a needle-nosed diamond delta with a V tail — long, thin
        // and built around its beam.
        "lance" => Frame {
            hull: &[(0.0, -22.0), (1.6, -14.0), (2.8, -7.0), (11.5, 3.0), (10.0, 8.0), (4.2, 9.5), (2.4, 12.5), (-2.4, 12.5), (-4.2, 9.5), (-10.0, 8.0), (-11.5, 3.0), (-2.8, -7.0), (-1.6, -14.0)],
            cockpit: &[(0.0, -13.0), (1.5, -9.5), (0.0, -5.5), (-1.5, -9.5)],
            tails: Some((3.4, 5.0, 6.8, 10.8)),
            canards: None,
            intake: None,
            engines: (1.8, 12.8),
            light: (10.4, 7.4),
        },
        // Wasp: a pocket flying wing, tailless and tiny.
        "wasp" => Frame {
            hull: &[(0.0, -13.0), (2.6, -5.0), (8.8, 3.0), (8.2, 7.0), (3.2, 7.5), (1.6, 10.5), (-1.6, 10.5), (-3.2, 7.5), (-8.2, 7.0), (-8.8, 3.0), (-2.6, -5.0)],
            cockpit: &[(0.0, -7.5), (1.5, -4.0), (0.0, -1.5), (-1.5, -4.0)],
            tails: None,
            canards: None,
            intake: None,
            engines: (1.6, 10.6),
            light: (8.4, 6.2),
        },
        // Needle: the slimmest frame — a spike of a nose, stubby wings
        // and a single outlet.
        "needle" => Frame {
            hull: &[(0.0, -23.0), (1.2, -14.0), (2.0, -5.0), (7.5, 5.0), (6.5, 8.0), (1.8, 8.5), (1.4, 12.0), (-1.4, 12.0), (-1.8, 8.5), (-6.5, 8.0), (-7.5, 5.0), (-2.0, -5.0), (-1.2, -14.0)],
            cockpit: &[(0.0, -14.0), (1.0, -10.5), (0.0, -6.5), (-1.0, -10.5)],
            tails: Some((1.4, 5.5, 3.4, 11.0)),
            canards: None,
            intake: None,
            engines: (0.0, 12.3),
            light: (7.0, 7.2),
        },
        // Ember: a diamond-wing air-superiority fighter with canted tails
        // and boxy twin nozzles.
        "ember" => Frame {
            hull: &[(0.0, -19.0), (2.8, -11.0), (4.6, -5.0), (14.0, 2.0), (13.0, 7.5), (6.0, 8.5), (5.0, 12.5), (-5.0, 12.5), (-6.0, 8.5), (-13.0, 7.5), (-14.0, 2.0), (-4.6, -5.0), (-2.8, -11.0)],
            cockpit: &[(0.0, -11.5), (2.2, -7.5), (0.0, -3.5), (-2.2, -7.5)],
            tails: Some((4.2, 4.0, 8.0, 10.5)),
            canards: None,
            intake: Some((4.4, -3.5)),
            engines: (2.6, 12.8),
            light: (13.4, 7.0),
        },
        // Halo: a wide flying wing with a sawtooth trailing edge.
        "halo" => Frame {
            hull: &[(0.0, -15.0), (4.5, -7.0), (17.0, 4.0), (18.0, 8.5), (10.0, 7.5), (5.5, 10.5), (0.0, 8.5), (-5.5, 10.5), (-10.0, 7.5), (-18.0, 8.5), (-17.0, 4.0), (-4.5, -7.0)],
            cockpit: &[(0.0, -9.0), (2.2, -5.5), (0.0, -2.5), (-2.2, -5.5)],
            tails: None,
            canards: None,
            intake: None,
            engines: (3.0, 9.6),
            light: (17.4, 8.0),
        },
        // Shard: a smaller flying wing with sharper, broken edges.
        "shard" => Frame {
            hull: &[(0.0, -16.0), (3.5, -8.0), (12.5, 3.0), (11.0, 8.0), (5.0, 7.0), (3.0, 11.0), (-3.0, 11.0), (-5.0, 7.0), (-11.0, 8.0), (-12.5, 3.0), (-3.5, -8.0)],
            cockpit: &[(0.0, -9.5), (1.7, -6.0), (0.0, -3.5), (-1.7, -6.0)],
            tails: None,
            canards: None,
            intake: None,
            engines: (2.4, 10.0),
            light: (11.4, 7.6),
        },
        // Aurora: a tailless lambda wing — a curved trailing edge and twin
        // outlets with nothing vertical to spoil it.
        "aurora" => Frame {
            hull: &[(0.0, -20.0), (2.8, -11.0), (5.4, -4.0), (15.0, 5.0), (12.5, 9.0), (6.0, 8.5), (3.2, 12.5), (-3.2, 12.5), (-6.0, 8.5), (-12.5, 9.0), (-15.0, 5.0), (-5.4, -4.0), (-2.8, -11.0)],
            cockpit: &[(0.0, -12.0), (1.9, -8.0), (0.0, -4.0), (-1.9, -8.0)],
            tails: None,
            canards: None,
            intake: Some((5.0, -3.2)),
            engines: (2.2, 12.8),
            light: (14.4, 6.0),
        },
        // Nova: a twin-engine diamond delta with DSI intakes and canted tails.
        "nova" => Frame {
            hull: &[(0.0, -19.0), (2.5, -11.0), (4.8, -4.0), (12.8, 3.0), (12.0, 8.0), (6.0, 9.0), (4.0, 12.5), (-4.0, 12.5), (-6.0, 9.0), (-12.0, 8.0), (-12.8, 3.0), (-4.8, -4.0), (-2.5, -11.0)],
            cockpit: &[(0.0, -11.5), (2.1, -7.5), (0.0, -3.5), (-2.1, -7.5)],
            tails: Some((4.0, 4.8, 7.4, 10.8)),
            canards: None,
            intake: Some((4.4, -3.2)),
            engines: (2.2, 12.8),
            light: (12.2, 7.4),
        },
        // Specter: a tiny dart-shaped drone wing, dark and hard to hit.
        "specter" => Frame {
            hull: &[(0.0, -14.0), (1.9, -6.0), (8.0, 4.0), (6.0, 7.5), (2.2, 6.5), (0.0, 9.5), (-2.2, 6.5), (-6.0, 7.5), (-8.0, 4.0), (-1.9, -6.0)],
            cockpit: &[(0.0, -8.5), (1.2, -5.5), (0.0, -3.0), (-1.2, -5.5)],
            tails: None,
            canards: None,
            intake: None,
            engines: (1.6, 9.2),
            light: (7.4, 6.2),
        },
        // Tempest: a wide-winged carrier fighter — the broadest span of the
        // twin-tailed frames, built to throw a spread.
        "tempest" => Frame {
            hull: &[(0.0, -18.0), (2.6, -10.0), (4.8, -4.0), (15.5, 3.0), (14.5, 7.5), (6.0, 8.5), (4.0, 12.5), (-4.0, 12.5), (-6.0, 8.5), (-14.5, 7.5), (-15.5, 3.0), (-4.8, -4.0), (-2.6, -10.0)],
            cockpit: &[(0.0, -10.5), (2.0, -6.8), (0.0, -3.5), (-2.0, -6.8)],
            tails: Some((4.0, 4.5, 7.6, 10.5)),
            canards: None,
            intake: Some((4.4, -3.2)),
            engines: (2.0, 12.8),
            light: (14.8, 7.0),
        },
        // Vanguard: a high-speed interceptor — long spike nose, small
        // swept wing, V tail and twin engines.
        "vanguard" => Frame {
            hull: &[(0.0, -22.0), (1.7, -13.0), (2.9, -5.0), (11.5, 4.0), (9.8, 8.0), (4.0, 9.0), (2.8, 12.5), (-2.8, 12.5), (-4.0, 9.0), (-9.8, 8.0), (-11.5, 4.0), (-2.9, -5.0), (-1.7, -13.0)],
            cockpit: &[(0.0, -13.0), (1.3, -9.2), (0.0, -5.5), (-1.3, -9.2)],
            tails: Some((3.4, 4.8, 6.4, 11.0)),
            canards: None,
            intake: None,
            engines: (1.8, 12.8),
            light: (10.4, 7.6),
        },
        // Obelisk: a heavy tailless wedge — broad shoulders, blunt tail and
        // a lot of armour between the engines and the point.
        "obelisk" => Frame {
            hull: &[(0.0, -18.0), (4.0, -8.0), (13.5, 2.0), (15.0, 8.0), (7.0, 9.0), (4.0, 13.0), (-4.0, 13.0), (-7.0, 9.0), (-15.0, 8.0), (-13.5, 2.0), (-4.0, -8.0)],
            cockpit: &[(0.0, -10.0), (2.0, -6.2), (0.0, -3.2), (-2.0, -6.2)],
            tails: None,
            canards: None,
            intake: None,
            engines: (2.6, 12.8),
            light: (14.4, 7.4),
        },
        // Zenith: the top frame — a tailless sixth-generation arrow with
        // long leading-edge strakes and the widest engine spacing.
        "zenith" => Frame {
            hull: &[(0.0, -23.0), (2.0, -14.0), (3.8, -6.0), (14.0, 3.0), (12.0, 9.0), (5.0, 8.5), (3.0, 13.0), (-3.0, 13.0), (-5.0, 8.5), (-12.0, 9.0), (-14.0, 3.0), (-3.8, -6.0), (-2.0, -14.0)],
            cockpit: &[(0.0, -14.0), (1.7, -10.0), (0.0, -5.5), (-1.7, -10.0)],
            tails: None,
            canards: None,
            intake: Some((4.0, -4.6)),
            engines: (2.0, 13.0),
            light: (13.2, 8.0),
        },
        _ => Frame {
            hull: &[(0.0, -14.0), (6.0, 2.0), (11.0, 10.0), (4.0, 8.0), (0.0, 12.0), (-4.0, 8.0), (-11.0, 10.0), (-6.0, 2.0)],
            cockpit: &[(0.0, -8.0), (2.6, -1.0), (0.0, 3.0), (-2.6, -1.0)],
            tails: Some((4.0, 4.0, 7.0, 10.0)),
            canards: None,
            intake: None,
            engines: (0.0, 12.0),
            light: (10.6, 9.4),
        },
    }
}

/// Draws a fighter at `(x, y)`, facing up, `scale` times its own size.
pub fn ship(ship: &Ship, x: f32, y: f32, scale: f32, thrust: f32, hurt: f32) {
    let c = rgb(ship.color);
    let body = mix(rgb(0x10101E), c, 0.25);
    let edge = mix(c, rgb(0xFFFFFF), hurt * 0.8);
    let f = frame(ship.id);
    let (ex, ey) = f.engines;
    let twin = ex > 0.5;
    gfx::transformed(x, y, 0.0, scale, scale, || {
        // Engine flare, one cone per outlet.
        if thrust > 0.0 {
            let len = 6.0 + 3.0 * thrust;
            let outlets: [(f32, f32); 2] = if twin { [(-ex, ey), (ex, ey)] } else { [(0.0, ey), (0.0, ey)] };
            gfx::additive(|| {
                for (i, &(ox, oy)) in outlets.iter().enumerate() {
                    if !twin && i == 1 {
                        break;
                    }
                    gfx::tri((ox - 2.2, oy), (ox + 2.2, oy), (ox, oy + len), fade(rgb(YELLOW), 0.8));
                    gfx::tri((ox - 1.2, oy), (ox + 1.2, oy), (ox, oy + len * 0.6), fade(rgb(0xFFFFFF), 0.9));
                }
            });
        }
        // Tails and canards sit under the hull, so the body overlaps their
        // roots the way it would on the real airframe.
        if let Some((rx, ry, tx, ty)) = f.tails {
            for side in [-1.0f32, 1.0] {
                let fin = [(side * rx, ry), (side * tx, ty), (side * (rx + 1.7), ry + 2.6)];
                gfx::poly_fill(&fin, mix(rgb(0x10101E), c, 0.18));
                gfx::poly_line(&fin, 1.0, fade(edge, 0.85));
            }
        }
        if let Some((rx, ry, tx, ty)) = f.canards {
            for side in [-1.0f32, 1.0] {
                let wing = [(side * rx, ry), (side * tx, ty), (side * (rx + 0.3), ry + 3.2)];
                gfx::poly_fill(&wing, body);
                gfx::poly_line(&wing, 1.0, fade(edge, 0.9));
            }
        }
        gfx::poly_fill(f.hull, body);
        gfx::poly_line(f.hull, 1.5, edge);
        // Panel lines: a spine, a highlight along each wing and the DSI bumps.
        if gfx::effects() {
            let spine = mix(c, rgb(0xFFFFFF), 0.4);
            gfx::line(0.0, f.hull[0].1 + 3.0, 0.0, ey - 3.2, 1.0, fade(spine, 0.42));
            // The widest point of the outline is the wing tip.
            let mut tip = f.hull[0];
            for p in f.hull.iter() {
                if p.0.abs() > tip.0.abs() {
                    tip = *p;
                }
            }
            for side in [-1.0f32, 1.0] {
                gfx::line(side * tip.0.abs() * 0.3, tip.1 * 0.75, side * tip.0.abs() * 0.9, tip.1, 1.0, fade(spine, 0.32));
            }
            if let Some((ix, iy)) = f.intake {
                for side in [-1.0f32, 1.0] {
                    gfx::line(side * ix, iy, side * (ix + 1.3), iy + 2.2, 1.0, fade(edge, 0.75));
                    gfx::line(side * (ix + 1.3), iy + 2.2, side * (ix + 0.9), iy + 4.0, 1.0, fade(edge, 0.55));
                }
            }
        }
        // Nozzles: one or two dark boxes with a hot core.
        let nozzles: [(f32, f32); 2] = if twin { [(-ex, ey), (ex, ey)] } else { [(0.0, ey), (0.0, ey)] };
        for (i, &(nx, ny)) in nozzles.iter().enumerate() {
            if !twin && i == 1 {
                break;
            }
            let w = if twin { 3.2 } else { 4.2 };
            gfx::rect(nx - w / 2.0, ny - 1.8, w, 3.6, fade(rgb(0x05030C), 0.95));
            gfx::rrect_lines(nx - w / 2.0, ny - 1.8, w, 3.6, 1.0, 1.1, fade(edge, 0.9));
            gfx::rect(nx - w * 0.22, ny - 1.0, w * 0.44, 2.0, fade(rgb(YELLOW), 0.85));
        }
        // Canopy, frame and a glint.
        gfx::poly_fill(f.cockpit, fade(mix(c, rgb(0xFFFFFF), 0.65), 0.88));
        gfx::poly_line(f.cockpit, 1.0, fade(edge, 0.9));
        gfx::line(0.0, f.cockpit[0].1 + 2.0, 0.0, f.cockpit[2].1 - 1.5, 0.9, fade(c, 0.55));
        // Wing-tip navigation lights.
        for side in [-1.0f32, 1.0] {
            gfx::circle(side * f.light.0, f.light.1, 1.3, edge);
        }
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

/// One hexagonal TIE solar panel centred at `(cx, cy)`.
fn tie_panel(cx: f32, cy: f32, w: f32, h: f32, body: Color, c: Color) {
    let pts = [
        (cx, cy - h),
        (cx + w, cy - h * 0.58),
        (cx + w, cy + h * 0.58),
        (cx, cy + h),
        (cx - w, cy + h * 0.58),
        (cx - w, cy - h * 0.58),
    ];
    gfx::poly_fill(&pts, body);
    gfx::poly_line(&pts, 1.4, c);
    // Panel ribs.
    gfx::line(cx - w * 0.45, cy - h * 0.42, cx - w * 0.45, cy + h * 0.42, 0.9, fade(c, 0.5));
    gfx::line(cx + w * 0.45, cy - h * 0.42, cx + w * 0.45, cy + h * 0.42, 0.9, fade(c, 0.5));
}

/// The spherical cockpit of a TIE, with its round window.
fn tie_ball(x: f32, y: f32, r: f32, body: Color, c: Color) {
    gfx::circle(x, y, r, body);
    gfx::ring(x, y, r - 1.2, r, 0.0, 360.0, c);
    gfx::circle(x, y, r * 0.38, c);
    gfx::circle(x - r * 0.1, y - r * 0.1, r * 0.16, fade(rgb(0xFFFFFF), 0.9));
}

/// A wedge destroyer with a bridge tower, drawn nose-down at `(x, y)`.
fn wedge(x: f32, y: f32, r: f32, body: Color, c: Color) {
    let hull = [
        (x, y + r * 1.35),
        (x + r * 0.3, y + r * 0.45),
        (x + r * 0.9, y - r * 0.82),
        (x + r * 0.5, y - r * 0.95),
        (x - r * 0.5, y - r * 0.95),
        (x - r * 0.9, y - r * 0.82),
        (x - r * 0.3, y + r * 0.45),
    ];
    gfx::poly_fill(&hull, body);
    gfx::poly_line(&hull, 1.7, c);
    // Deck seams.
    gfx::line(x, y + r * 1.05, x, y - r * 0.72, 1.0, fade(c, 0.5));
    gfx::line(x - r * 0.5, y - r * 0.42, x + r * 0.5, y - r * 0.42, 1.0, fade(c, 0.42));
    // Bridge tower.
    let bridge = [
        (x - r * 0.2, y - r * 0.72),
        (x - r * 0.11, y - r * 1.04),
        (x + r * 0.11, y - r * 1.04),
        (x + r * 0.2, y - r * 0.72),
    ];
    gfx::poly_fill(&bridge, body);
    gfx::poly_line(&bridge, 1.2, c);
    gfx::circle(x, y - r * 1.02, 1.5, c);
    // Engine block.
    for dx in [-r * 0.56, 0.0, r * 0.56] {
        gfx::circle(x + dx, y - r * 0.88, 1.5, fade(c, 0.85));
    }
}

/// Draws an enemy at `(x, y)`. Every kind is an Imperial silhouette — TIE
/// variants, wedge destroyers, walkers and battle stations — kept in the
/// neon style: dark hulls, bright outlines, one glow.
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
        // TIE fighter: ball cockpit between two hexagonal solar panels.
        Enemy::Drone => {
            gfx::transformed(x, y, (spin * 0.6).sin() * 8.0, 1.0, 1.0, || {
                gfx::line(-r * 0.5, 0.0, -r * 0.92, 0.0, 2.0, fade(c, 0.8));
                gfx::line(r * 0.5, 0.0, r * 0.92, 0.0, 2.0, fade(c, 0.8));
                tie_panel(-r * 1.06, 0.0, r * 0.36, r * 1.05, body, c);
                tie_panel(r * 1.06, 0.0, r * 0.36, r * 1.05, body, c);
                tie_ball(0.0, 0.0, r * 0.52, body, c);
            });
        }
        // TIE interceptor: dagger wings pointing forward.
        Enemy::Weaver => {
            gfx::transformed(x, y, (spin * 2.0).sin() * 16.0, 1.0, 1.0, || {
                for side in [-1.0f32, 1.0] {
                    let wing = [
                        (side * r * 0.5, 0.0),
                        (side * r * 1.3, -r * 0.55),
                        (side * r * 1.15, r * 0.2),
                        (side * r * 0.9, r * 0.95),
                        (side * r * 0.55, r * 0.6),
                    ];
                    gfx::poly_fill(&wing, body);
                    gfx::poly_line(&wing, 1.4, c);
                    gfx::line(side * r * 0.55, 0.0, side * r * 1.05, -r * 0.1, 1.0, fade(c, 0.55));
                }
                tie_ball(0.0, 0.0, r * 0.5, body, c);
            });
        }
        // Imperial gun emplacement: a hex base and a turning twin mount.
        Enemy::Turret => {
            let mut pts = [(0.0f32, 0.0f32); 6];
            for (i, p) in pts.iter_mut().enumerate() {
                let a = i as f32 / 6.0 * std::f32::consts::TAU;
                *p = (x + a.cos() * r, y + a.sin() * r);
            }
            gfx::poly_fill(&pts, body);
            gfx::poly_line(&pts, 1.5, c);
            gfx::circle(x, y, r * 0.5, body);
            gfx::ring(x, y, r * 0.5 - 1.3, r * 0.5, 0.0, 360.0, c);
            for dx in [-r * 0.24, r * 0.24] {
                gfx::line(x + dx, y + r * 0.25, x + dx, y + r * 1.1, 2.2, fade(c, 0.9));
                gfx::circle(x + dx, y + r * 1.1, 1.6, c);
            }
            let a = spin * 1.5;
            gfx::line(
                x + a.cos() * r * 0.2,
                y - r * 0.1 + a.sin() * r * 0.2,
                x + a.cos() * r * 0.48,
                y - r * 0.1 + a.sin() * r * 0.48,
                1.2,
                fade(c, 0.7),
            );
            gfx::circle(x, y - r * 0.1, r * 0.14, fade(rgb(0xFFFFFF), 0.9));
        }
        // TIE striker: a flat-winged dart that dives straight at you.
        Enemy::Charger => {
            gfx::transformed(x, y, (spin * 1.4).sin() * 6.0, 1.0, 1.0, || {
                for side in [-1.0f32, 1.0] {
                    let wing = [
                        (side * r * 0.28, -r * 0.2),
                        (side * r * 1.25, -r * 0.42),
                        (side * r * 1.45, 0.0),
                        (side * r * 1.25, r * 0.42),
                        (side * r * 0.28, r * 0.2),
                    ];
                    gfx::poly_fill(&wing, body);
                    gfx::poly_line(&wing, 1.4, c);
                    gfx::line(side * r * 0.6, -r * 0.2, side * r * 0.6, r * 0.2, 1.0, fade(c, 0.55));
                    gfx::line(side * r * 0.95, -r * 0.28, side * r * 0.95, r * 0.28, 1.0, fade(c, 0.55));
                }
                let hull = [
                    (0.0, -r * 1.35),
                    (r * 0.3, -r * 0.2),
                    (r * 0.24, r * 1.05),
                    (0.0, r * 1.25),
                    (-r * 0.24, r * 1.05),
                    (-r * 0.3, -r * 0.2),
                ];
                gfx::poly_fill(&hull, body);
                gfx::poly_line(&hull, 1.5, c);
                gfx::circle(0.0, -r * 0.35, r * 0.2, c);
                gfx::line(0.0, r * 0.2, 0.0, r * 1.0, 1.0, fade(c, 0.65));
            });
        }
        // TIE defender: three radial wings around the ball.
        Enemy::Spinner => {
            for i in 0..3 {
                let a = spin * 2.4 + i as f32 / 3.0 * std::f32::consts::TAU;
                let (ca, sa) = (a.cos(), a.sin());
                let (px, py) = (-sa, ca);
                let wing = [
                    (x + ca * r * 0.45 + px * r * 0.16, y + sa * r * 0.45 + py * r * 0.16),
                    (x + ca * r * 1.38 + px * r * 0.34, y + sa * r * 1.38 + py * r * 0.34),
                    (x + ca * r * 1.38 - px * r * 0.34, y + sa * r * 1.38 - py * r * 0.34),
                    (x + ca * r * 0.45 - px * r * 0.16, y + sa * r * 0.45 - py * r * 0.16),
                ];
                gfx::poly_fill(&wing, body);
                gfx::poly_line(&wing, 1.4, c);
            }
            tie_ball(x, y, r * 0.44, body, c);
        }
        // AT-AT: armoured body, head with twin cannons, four jointed legs.
        Enemy::Brute => {
            for side in [-1.0f32, 1.0] {
                gfx::line(x + side * r * 0.42, y + r * 0.3, x + side * r * 0.5, y + r * 0.78, 2.0, fade(c, 0.5));
                gfx::line(x + side * r * 0.5, y + r * 0.78, x + side * r * 0.42, y + r * 1.12, 2.0, fade(c, 0.5));
            }
            let hull = [
                (x - r * 0.78, y - r * 0.34),
                (x + r * 0.6, y - r * 0.34),
                (x + r * 0.78, y - r * 0.1),
                (x + r * 0.78, y + r * 0.22),
                (x + r * 0.55, y + r * 0.38),
                (x - r * 0.78, y + r * 0.38),
                (x - r * 0.88, y + r * 0.05),
            ];
            gfx::poly_fill(&hull, body);
            gfx::poly_line(&hull, 1.8, c);
            gfx::line(x - r * 0.6, y + r * 0.02, x + r * 0.55, y + r * 0.02, 1.0, fade(c, 0.5));
            gfx::line(x - r * 0.25, y - r * 0.3, x - r * 0.25, y + r * 0.34, 1.0, fade(c, 0.38));
            // Head and its cannons, facing down the field.
            gfx::rect(x - r * 0.3, y + r * 0.36, r * 0.62, r * 0.42, body);
            gfx::rrect_lines(x - r * 0.3, y + r * 0.36, r * 0.62, r * 0.42, 2.0, 1.5, c);
            gfx::line(x - r * 0.18, y + r * 0.78, x - r * 0.18, y + r * 1.12, 2.0, c);
            gfx::line(x + r * 0.18, y + r * 0.78, x + r * 0.18, y + r * 1.12, 2.0, c);
            gfx::circle(x - r * 0.12, y + r * 0.55, r * 0.08, c);
            gfx::circle(x + r * 0.12, y + r * 0.55, r * 0.08, c);
            for side in [-1.0f32, 1.0] {
                gfx::line(x + side * r * 0.62, y + r * 0.3, x + side * r * 0.78, y + r * 0.78, 2.4, fade(c, 0.9));
                gfx::line(x + side * r * 0.78, y + r * 0.78, x + side * r * 0.66, y + r * 1.14, 2.4, fade(c, 0.9));
                gfx::circle(x + side * r * 0.78, y + r * 0.78, 1.8, c);
            }
        }
        // Imperial shield ship: a wedge destroyer inside a faint bubble.
        Enemy::Warden => {
            gfx::ring(x, y, r * 1.22, r * 1.32, 0.0, 360.0, fade(c, 0.35));
            wedge(x, y, r, body, c);
        }
        // Twin TIE balls joined by a strut, a panel on each outer side.
        Enemy::Splitter => {
            gfx::line(x - r * 0.95, 0.0, x - r * 0.45, 0.0, 2.0, fade(c, 0.8));
            gfx::line(x + r * 0.45, 0.0, x + r * 0.95, 0.0, 2.0, fade(c, 0.8));
            tie_panel(x - r * 1.06, y, r * 0.32, r * 0.95, body, c);
            tie_panel(x + r * 1.06, y, r * 0.32, r * 0.95, body, c);
            gfx::rect(x - r * 0.32, y - r * 0.14, r * 0.64, r * 0.28, body);
            gfx::rrect_lines(x - r * 0.32, y - r * 0.14, r * 0.64, r * 0.28, 1.0, 1.2, fade(c, 0.8));
            tie_ball(x - r * 0.42, y, r * 0.42, body, c);
            tie_ball(x + r * 0.42, y, r * 0.42, body, c);
        }
        // Spear-nosed destroyer: a narrow wedge with its bridge tower.
        Enemy::Lancer => {
            wedge(x, y, r * 0.86, body, c);
        }
        // TIE bomber: panels and a bomb bay under the ball.
        Enemy::Bomber => {
            gfx::transformed(x, y, (spin * 0.35).sin() * 10.0, 1.0, 1.0, || {
                gfx::line(-r * 0.42, 0.0, -r * 0.9, 0.0, 2.0, fade(c, 0.8));
                gfx::line(r * 0.42, 0.0, r * 0.9, 0.0, 2.0, fade(c, 0.8));
                tie_panel(-r * 1.04, 0.0, r * 0.34, r * 1.0, body, c);
                tie_panel(r * 1.04, 0.0, r * 0.34, r * 1.0, body, c);
                gfx::rect(-r * 0.34, r * 0.15, r * 0.68, r * 0.72, body);
                gfx::rrect_lines(-r * 0.34, r * 0.15, r * 0.68, r * 0.72, 2.0, 1.4, c);
                for dy in [r * 0.34, r * 0.56] {
                    gfx::line(-r * 0.2, dy, r * 0.2, dy, 1.0, fade(c, 0.55));
                }
                gfx::circle(0.0, r * 0.84, r * 0.1, c);
                tie_ball(0.0, -r * 0.12, r * 0.44, body, c);
            });
        }
        // TIE advanced: bent wings with a heavier root.
        Enemy::Hunter => {
            gfx::transformed(x, y, (spin * 0.8).sin() * 14.0, 1.0, 1.0, || {
                for side in [-1.0f32, 1.0] {
                    let wing = [
                        (side * r * 0.5, -r * 0.5),
                        (side * r * 1.12, -r * 0.62),
                        (side * r * 0.94, 0.0),
                        (side * r * 1.12, r * 0.62),
                        (side * r * 0.5, r * 0.5),
                        (side * r * 0.72, 0.0),
                    ];
                    gfx::poly_fill(&wing, body);
                    gfx::poly_line(&wing, 1.4, c);
                    gfx::line(side * r * 0.58, -r * 0.24, side * r * 0.92, -r * 0.34, 1.0, fade(c, 0.55));
                    gfx::line(side * r * 0.58, r * 0.24, side * r * 0.92, r * 0.34, 1.0, fade(c, 0.55));
                }
                gfx::line(-r * 0.46, 0.0, -r * 0.9, 0.0, 1.8, fade(c, 0.8));
                gfx::line(r * 0.46, 0.0, r * 0.9, 0.0, 1.8, fade(c, 0.8));
                tie_ball(0.0, 0.0, r * 0.5, body, c);
            });
        }
        // Pocket TIE drone: a ball with two swept stubs.
        Enemy::Wisp => {
            let rr = r * (0.9 + 0.1 * (spin * 4.0).sin());
            for side in [-1.0f32, 1.0] {
                let wing = [(side * rr * 0.35, -rr * 0.25), (side * rr * 1.15, rr * 0.45), (side * rr * 0.45, rr * 0.4)];
                gfx::poly_fill(&wing, body);
                gfx::poly_line(&wing, 1.2, c);
            }
            gfx::circle(x, y, rr * 0.46, body);
            gfx::ring(x, y, rr * 0.46 - 1.1, rr * 0.46, 0.0, 360.0, c);
            gfx::circle(x, y, rr * 0.18, c);
            gfx::circle(x - rr * 0.22, y + rr * 0.95, 1.5, fade(rgb(base), 0.7));
            gfx::circle(x + rr * 0.22, y + rr * 0.95, 1.5, fade(rgb(base), 0.7));
        }
        // Battle station: sphere, equator trench and a superlaser dish.
        Enemy::Prism => {
            gfx::transformed(x, y, spin.to_degrees() * 1.2, 1.0, 1.0, || {
                gfx::circle(0.0, 0.0, r * 0.92, body);
                gfx::ring(0.0, 0.0, r * 0.92 - 1.6, r * 0.92, 0.0, 360.0, c);
                gfx::line(-r * 0.86, r * 0.08, r * 0.86, r * 0.08, 1.0, fade(c, 0.55));
                gfx::line(-r * 0.5, -r * 0.42, r * 0.5, -r * 0.42, 0.9, fade(c, 0.38));
                gfx::line(-r * 0.58, r * 0.5, r * 0.58, r * 0.5, 0.9, fade(c, 0.38));
                gfx::circle(-r * 0.22, -r * 0.18, r * 0.36, fade(rgb(0x05030C), 0.72));
                gfx::ring(-r * 0.22, -r * 0.18, r * 0.36 - 1.3, r * 0.36, 0.0, 360.0, c);
                gfx::circle(-r * 0.22, -r * 0.18, r * 0.14, fade(rgb(0xFFFFFF), 0.95));
                gfx::circle(r * 0.42, -r * 0.34, 1.5, fade(c, 0.7));
                gfx::circle(r * 0.5, r * 0.42, 1.2, fade(c, 0.6));
            });
            gfx::transformed(x, y, -spin.to_degrees() * 2.0, 1.0, 1.0, || {
                let pts = [(0.0, -r * 1.15), (r * 0.4, 0.0), (0.0, r * 1.15), (-r * 0.4, 0.0)];
                gfx::poly_line(&pts, 1.1, fade(c, 0.65));
            });
        }
        // Scout walker: wide cabin, viewport slit, chin guns, jointed legs.
        Enemy::Crawler => {
            for side in [-1.0f32, 1.0] {
                gfx::line(x + side * r * 0.42, y + r * 0.28, x + side * r * 0.56, y + r * 0.72, 2.0, fade(c, 0.5));
                gfx::line(x + side * r * 0.56, y + r * 0.72, x + side * r * 0.44, y + r * 1.05, 2.0, fade(c, 0.5));
            }
            let hull = [
                (x - r * 0.78, y - r * 0.1),
                (x - r * 0.55, y - r * 0.38),
                (x + r * 0.55, y - r * 0.38),
                (x + r * 0.78, y - r * 0.1),
                (x + r * 0.66, y + r * 0.34),
                (x - r * 0.66, y + r * 0.34),
            ];
            gfx::poly_fill(&hull, body);
            gfx::poly_line(&hull, 1.6, c);
            gfx::line(x - r * 0.34, y - r * 0.1, x + r * 0.34, y - r * 0.1, 1.6, c);
            gfx::line(x - r * 0.22, y + r * 0.34, x - r * 0.22, y + r * 0.72, 2.0, fade(c, 0.9));
            gfx::line(x + r * 0.22, y + r * 0.34, x + r * 0.22, y + r * 0.72, 2.0, fade(c, 0.9));
            for side in [-1.0f32, 1.0] {
                gfx::line(x + side * r * 0.62, y + r * 0.28, x + side * r * 0.82, y + r * 0.72, 2.4, fade(c, 0.95));
                gfx::line(x + side * r * 0.82, y + r * 0.72, x + side * r * 0.7, y + r * 1.08, 2.4, fade(c, 0.95));
                gfx::circle(x + side * r * 0.82, y + r * 0.72, 1.8, c);
            }
            gfx::circle(x - r * 0.18, y - r * 0.2, 1.5, c);
            gfx::circle(x + r * 0.18, y - r * 0.2, 1.5, c);
        }
        // The battle station, full size: equator trench, dish, superlaser.
        Enemy::Gyre => {
            gfx::circle(x, y, r * 0.95, body);
            gfx::ring(x, y, r * 0.95 - 2.0, r * 0.95, 0.0, 360.0, c);
            gfx::line(x - r * 0.86, y + r * 0.12, x + r * 0.86, y + r * 0.12, 1.4, fade(c, 0.65));
            gfx::line(x - r * 0.55, y - r * 0.42, x + r * 0.55, y - r * 0.42, 0.9, fade(c, 0.4));
            gfx::line(x - r * 0.6, y + r * 0.5, x + r * 0.6, y + r * 0.5, 0.9, fade(c, 0.4));
            gfx::circle(x, y - r * 0.22, r * 0.4, fade(rgb(0x05030C), 0.75));
            gfx::ring(x, y - r * 0.22, r * 0.4 - 1.6, r * 0.4, 0.0, 360.0, c);
            gfx::circle(x, y - r * 0.22, r * 0.15, fade(rgb(0xFFFFFF), 0.95));
            // A patrol of tiny lights along the trench.
            for i in 0..3 {
                let a = spin * 1.6 + i as f32 / 3.0 * std::f32::consts::TAU;
                gfx::circle(x + a.cos() * r * 0.7, y + r * 0.12 + a.sin() * r * 0.1, 1.5, c);
            }
        }
        // Lambda shuttle: pointed hull between two swept wings and a fin.
        Enemy::Falcon => {
            gfx::transformed(x, y, (spin * 0.6).sin() * 12.0, 1.0, 1.0, || {
                for side in [-1.0f32, 1.0] {
                    let wing = [
                        (side * r * 0.38, -r * 0.3),
                        (side * r * 1.3, r * 0.85),
                        (side * r * 0.92, r * 1.0),
                        (side * r * 0.34, r * 0.5),
                    ];
                    gfx::poly_fill(&wing, body);
                    gfx::poly_line(&wing, 1.4, c);
                    gfx::line(side * r * 0.52, -r * 0.08, side * r * 1.0, r * 0.7, 1.0, fade(c, 0.55));
                }
                let fin = [(0.0, -r * 0.55), (r * 0.16, r * 1.25), (-r * 0.16, r * 1.25)];
                gfx::poly_fill(&fin, body);
                gfx::poly_line(&fin, 1.2, fade(c, 0.85));
                let hull = [
                    (0.0, -r * 1.25),
                    (r * 0.36, -r * 0.35),
                    (r * 0.44, r * 0.8),
                    (r * 0.26, r * 1.05),
                    (-r * 0.26, r * 1.05),
                    (-r * 0.44, r * 0.8),
                    (-r * 0.36, -r * 0.35),
                ];
                gfx::poly_fill(&hull, body);
                gfx::poly_line(&hull, 1.5, c);
                gfx::line(0.0, -r * 0.9, 0.0, r * 0.85, 1.0, fade(c, 0.5));
                gfx::circle(0.0, -r * 0.25, r * 0.16, c);
                gfx::circle(0.0, r * 0.9, r * 0.12, fade(c, 0.8));
            });
        }
    }
}

/// The boss: an Imperial capital ship or station. Each sector fields a
/// different body, so the fourth boss is not the first one in another colour.
pub fn boss(x: f32, y: f32, radius: f32, spin: f32, flash: f32, phase: u32, accent: u32, time: f32, shape: u32) {
    let c = mix(rgb(accent), rgb(0xFFFFFF), flash);
    let body = mix(rgb(0x16082A), rgb(accent), 0.3);
    gfx::light(x, y, radius * 3.0, fade(c, 0.20 + 0.05 * (time * 3.0).sin()));
    match shape {
        // Super Star Destroyer: a long wedge, bridge tower, engine bank and
        // turbolaser turrets turning along its flanks.
        1 => {
            let arms = 5 + phase * 2;
            gfx::transformed(x, y, spin.to_degrees() * 30.0, 1.0, 1.0, || {
                for i in 0..arms {
                    let a = i as f32 / arms as f32 * std::f32::consts::TAU;
                    let (ax, ay) = (a.cos() * radius * 1.45, a.sin() * radius * 1.1);
                    gfx::line(0.0, 0.0, ax, ay, 1.6, fade(c, 0.32));
                    gfx::circle(ax, ay, 4.2, c);
                    gfx::circle(ax, ay, 1.8, fade(rgb(0xFFFFFF), 0.8));
                }
            });
            // Wedge hull, nose down.
            let hull = [
                (x, y + radius * 1.55),
                (x + radius * 0.42, y + radius * 0.5),
                (x + radius * 1.35, y - radius * 0.85),
                (x + radius * 0.95, y - radius * 1.02),
                (x - radius * 0.95, y - radius * 1.02),
                (x - radius * 1.35, y - radius * 0.85),
                (x - radius * 0.42, y + radius * 0.5),
            ];
            gfx::poly_fill(&hull, body);
            gfx::poly_line(&hull, 2.4, c);
            // Deck seams and trenches.
            gfx::line(x, y + radius * 1.2, x, y - radius * 0.75, 1.2, fade(c, 0.55));
            gfx::line(x - radius * 0.8, y - radius * 0.45, x + radius * 0.8, y - radius * 0.45, 1.2, fade(c, 0.45));
            gfx::line(x - radius * 0.45, y + radius * 0.1, x + radius * 0.45, y + radius * 0.1, 1.0, fade(c, 0.4));
            // Bridge tower.
            let bridge = [
                (x - radius * 0.22, y - radius * 0.78),
                (x - radius * 0.12, y - radius * 1.12),
                (x + radius * 0.12, y - radius * 1.12),
                (x + radius * 0.22, y - radius * 0.78),
            ];
            gfx::poly_fill(&bridge, body);
            gfx::poly_line(&bridge, 1.8, c);
            gfx::circle(x, y - radius * 1.1, 2.6, fade(rgb(0xFFFFFF), 0.9));
            // Engine bank.
            for dx in [-0.78, -0.3, 0.3, 0.78] {
                gfx::circle(x + radius * dx, y - radius * 0.94, 3.2, fade(c, 0.85));
            }
        }
        // Twin stations: two battle moons joined by a command bridge.
        2 => {
            let lobe = radius * 0.62;
            let dx = radius * 0.82;
            gfx::rect(x - dx, y - lobe * 0.22, dx * 2.0, lobe * 0.44, body);
            gfx::rect(x - dx, y - lobe * 0.22, dx * 2.0, 2.0, fade(c, 0.8));
            gfx::line(x - dx, y + lobe * 0.22, x + dx, y + lobe * 0.22, 1.4, fade(c, 0.6));
            for side in [-1.0, 1.0] {
                let cx = x + side * dx;
                gfx::circle(cx, y, lobe, body);
                gfx::ring(cx, y, lobe, lobe + 2.4, 0.0, 360.0, c);
                // Equator trench and superlaser dish on each moon.
                gfx::line(cx - lobe * 0.88, y + lobe * 0.14, cx + lobe * 0.88, y + lobe * 0.14, 1.2, fade(c, 0.55));
                gfx::circle(cx, y - lobe * 0.22, lobe * 0.34, fade(rgb(0x05030C), 0.75));
                gfx::ring(cx, y - lobe * 0.22, lobe * 0.34 - 1.4, lobe * 0.34, 0.0, 360.0, c);
                gfx::circle(cx, y - lobe * 0.22, lobe * 0.12, fade(rgb(0xFFFFFF), 0.95));
                // A TIE patrol circling each station.
                let a = spin * 2.0 + side;
                gfx::circle(cx + a.cos() * lobe * 1.25, y + a.sin() * lobe * 1.25, 4.0, c);
            }
            gfx::circle(x, y, radius * 0.16, fade(rgb(0xFFFFFF), 0.9));
        }
        // The ring station: a hollow wheel with gun pods around the rim.
        3 => {
            gfx::ring(x, y, radius * 0.78, radius * 1.02, 0.0, 360.0, c);
            gfx::ring(x, y, radius * 0.4, radius * 0.5, 0.0, 360.0, fade(c, 0.8));
            gfx::line(x - radius * 0.78, y, x - radius * 0.5, y, 1.4, fade(c, 0.6));
            gfx::line(x + radius * 0.5, y, x + radius * 0.78, y, 1.4, fade(c, 0.6));
            gfx::line(x, y - radius * 0.78, x, y - radius * 0.5, 1.4, fade(c, 0.6));
            gfx::line(x, y + radius * 0.5, x, y + radius * 0.78, 1.4, fade(c, 0.6));
            let pods = 5 + phase;
            for i in 0..pods {
                let a = spin * 1.4 + i as f32 / pods as f32 * std::f32::consts::TAU;
                let px = x + a.cos() * radius * 0.9;
                let py = y + a.sin() * radius * 0.9;
                let pod = [
                    (px, py - 6.0),
                    (px + 5.0, py - 3.0),
                    (px + 5.0, py + 3.0),
                    (px, py + 6.0),
                    (px - 5.0, py + 3.0),
                    (px - 5.0, py - 3.0),
                ];
                gfx::poly_fill(&pod, body);
                gfx::poly_line(&pod, 1.4, c);
                gfx::circle(px, py, 1.6, fade(rgb(0xFFFFFF), 0.9));
            }
            gfx::circle(x, y, radius * 0.16, fade(rgb(0xFFFFFF), 0.9));
        }
        // The walker fortress: a hex hull on eight jointed legs, with a
        // turbolaser head slung underneath.
        4 => {
            polygon(x, y, 6, radius * 0.72, spin, body, c, 2.4);
            let legs = 8;
            for i in 0..legs {
                let a = spin * 0.6 + i as f32 / legs as f32 * std::f32::consts::TAU;
                let knee = (a.cos() * radius * 0.9, a.sin() * radius * 0.9);
                let tip = (a.cos() * radius * 1.5, a.sin() * radius * 1.5);
                gfx::line(x, y, x + knee.0, y + knee.1, 3.0, fade(c, 0.85));
                gfx::line(x + knee.0, y + knee.1, x + tip.0, y + tip.1, 2.0, fade(c, 0.7));
                gfx::circle(x + knee.0, y + knee.1, 3.0, fade(c, 0.9));
                gfx::circle(x + tip.0, y + tip.1, 3.4, c);
            }
            gfx::ring(x, y, radius * 0.24, radius * 0.34, 0.0, 360.0, fade(c, 0.9));
            // Armour seams across the hex.
            gfx::line(x - radius * 0.5, y - radius * 0.2, x + radius * 0.5, y - radius * 0.2, 1.2, fade(c, 0.5));
            gfx::line(x - radius * 0.42, y + radius * 0.28, x + radius * 0.42, y + radius * 0.28, 1.2, fade(c, 0.5));
            // Head turret.
            gfx::rect(x - radius * 0.16, y + radius * 0.55, radius * 0.32, radius * 0.36, body);
            gfx::rrect_lines(x - radius * 0.16, y + radius * 0.55, radius * 0.32, radius * 0.36, 2.0, 1.6, c);
            gfx::line(x - radius * 0.08, y + radius * 0.91, x - radius * 0.08, y + radius * 1.2, 2.0, c);
            gfx::line(x + radius * 0.08, y + radius * 0.91, x + radius * 0.08, y + radius * 1.2, 2.0, c);
            gfx::circle(x, y, radius * 0.1, fade(rgb(0xFFFFFF), 0.9));
        }
        // The final core: a battle moon — superlaser dish, equator trench
        // and a ring of orbiting defence platforms.
        _ => {
            gfx::circle(x, y, radius * 0.86, body);
            gfx::ring(x, y, radius * 0.86 - 2.4, radius * 0.86, 0.0, 360.0, c);
            // Equator trench and latitude seams.
            gfx::line(x - radius * 0.8, y + radius * 0.1, x + radius * 0.8, y + radius * 0.1, 1.6, fade(c, 0.65));
            gfx::line(x - radius * 0.5, y - radius * 0.42, x + radius * 0.5, y - radius * 0.42, 1.0, fade(c, 0.4));
            gfx::line(x - radius * 0.56, y + radius * 0.5, x + radius * 0.56, y + radius * 0.5, 1.0, fade(c, 0.4));
            // Superlaser dish.
            gfx::circle(x, y - radius * 0.2, radius * 0.4, fade(rgb(0x05030C), 0.78));
            gfx::ring(x, y - radius * 0.2, radius * 0.4 - 2.0, radius * 0.4, 0.0, 360.0, c);
            gfx::circle(x, y - radius * 0.2, radius * 0.15, fade(rgb(0xFFFFFF), 0.95));
            // Orbiting defence platforms.
            gfx::transformed(x, y, -spin.to_degrees() * 40.0, 1.0, 1.0, || {
                let r = radius * 1.12;
                let pts = [(-r * 0.62, -r * 0.62), (r * 0.62, -r * 0.62), (r * 0.62, r * 0.62), (-r * 0.62, r * 0.62)];
                gfx::poly_line(&pts, 1.8, fade(c, 0.55));
            });
            for i in 0..6 {
                let a = spin * 2.0 + i as f32 / 6.0 * std::f32::consts::TAU;
                let px = x + a.cos() * radius * 1.3;
                let py = y + a.sin() * radius * 1.3;
                gfx::line(x, y, px, py, 1.2, fade(c, 0.3));
                gfx::circle(px, py, 3.2, c);
            }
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

/// The icon that stands for a HUD readout instead of a text label.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HudIcon {
    Hull,
    Shield,
    Bomb,
    Score,
    Combo,
    Shard,
    Stage,
    Timer,
}

fn icon_poly(pts: &[(f32, f32)], x: f32, y: f32, r: f32) -> Vec<(f32, f32)> {
    pts.iter().map(|&(dx, dy)| (x + dx * r, y + dy * r)).collect()
}

/// Draws one compact neon HUD icon centred on `(x, y)`, sized `s` units.
pub fn hud_icon(icon: HudIcon, x: f32, y: f32, s: f32, color: u32) {
    let c = rgb(color);
    let r = s * 0.5;
    let line = |pts: &[(f32, f32)], w: f32, col| {
        let p = icon_poly(pts, x, y, r);
        gfx::poly_line(&p, w, col);
    };
    match icon {
        HudIcon::Hull => {
            // A tiny stealth-airframe silhouette: the ship's own health.
            let p = icon_poly(&[(0.0, -1.0), (0.72, 0.2), (0.9, 0.82), (0.25, 0.55), (0.0, 0.9), (-0.25, 0.55), (-0.9, 0.82), (-0.72, 0.2)], x, y, r);
            gfx::poly_fill(&p, fade(c, 0.28));
            gfx::poly_line(&p, 1.5, c);
            gfx::line(x, y - r * 0.65, x, y + r * 0.55, 1.0, fade(c, 0.75));
        }
        HudIcon::Shield => {
            let p = icon_poly(&[(0.0, -1.0), (0.82, -0.62), (0.68, 0.35), (0.0, 1.0), (-0.68, 0.35), (-0.82, -0.62)], x, y, r);
            gfx::poly_fill(&p, fade(c, 0.22));
            gfx::poly_line(&p, 1.5, c);
            gfx::circle(x, y - r * 0.08, r * 0.18, fade(c, 0.85));
        }
        HudIcon::Bomb => {
            gfx::circle(x, y + r * 0.14, r * 0.62, fade(c, 0.25));
            gfx::ring(x, y + r * 0.14, r * 0.56, r * 0.68, 0.0, 360.0, c);
            gfx::line(x, y - r * 0.48, x + r * 0.35, y - r * 0.92, 1.4, c);
            gfx::circle(x + r * 0.42, y - r * 0.96, r * 0.18, fade(rgb(0xFFFFFF), 0.9));
        }
        HudIcon::Score => {
            let mut star = Vec::with_capacity(10);
            for i in 0..10 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let rad = if i % 2 == 0 { r } else { r * 0.45 };
                star.push((x + a.cos() * rad, y + a.sin() * rad));
            }
            gfx::poly_fill(&star, fade(c, 0.3));
            gfx::poly_line(&star, 1.4, c);
        }
        HudIcon::Combo => {
            let p = icon_poly(&[(0.18, -1.0), (-0.62, 0.08), (-0.05, 0.08), (-0.28, 1.0), (0.66, -0.16), (0.06, -0.16)], x, y, r);
            gfx::poly_fill(&p, fade(c, 0.45));
            gfx::poly_line(&p, 1.3, c);
        }
        HudIcon::Shard => {
            let p = icon_poly(&[(0.0, -1.0), (0.72, 0.0), (0.0, 1.0), (-0.72, 0.0)], x, y, r);
            gfx::poly_fill(&p, fade(c, 0.3));
            gfx::poly_line(&p, 1.5, c);
            gfx::line(x, y - r * 0.85, x, y + r * 0.85, 1.0, fade(c, 0.7));
            gfx::line(x - r * 0.6, y, x + r * 0.6, y, 1.0, fade(c, 0.45));
        }
        HudIcon::Stage => {
            gfx::ring(x, y, r * 0.72, r * 0.86, 0.0, 360.0, c);
            gfx::ring(x, y, r * 0.24, r * 0.34, 0.0, 360.0, fade(c, 0.8));
            gfx::line(x - r, y, x - r * 0.45, y, 1.3, c);
            gfx::line(x + r * 0.45, y, x + r, y, 1.3, c);
            gfx::line(x, y - r, x, y - r * 0.45, 1.3, c);
            gfx::line(x, y + r * 0.45, x, y + r, 1.3, c);
        }
        HudIcon::Timer => {
            gfx::ring(x, y, r * 0.7, r * 0.84, 0.0, 360.0, c);
            gfx::line(x, y, x, y - r * 0.52, 1.6, c);
            gfx::line(x, y, x + r * 0.42, y + r * 0.2, 1.6, c);
            line(&[(-0.34, -0.98), (0.34, -0.98)], 1.5, c);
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
