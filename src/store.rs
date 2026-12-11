//! The Store art, drawn by the game's own renderer so the card, the cover
//! and the game share one palette and one line weight: the icon fills its
//! square, the cover is 16:9 key art, and the pattern is a seamless tile
//! with transparency that the Store lays over the cartridge colour.
//!
//! Rendered with `NEON_SKIES_SCENE=icon|cover|pattern`, never by the game
//! itself.

use crate::art;
use crate::data;
use crate::gfx::{self, fade, rgb, Align, View, FIELD_W, H};
use crate::levels::Enemy;
use raylib_sys::{self as ffi};
use std::ffi::CString;

/// Whether a capture scene is one of the Store's pieces of art.
pub fn is_scene(name: &str) -> bool {
    matches!(name, "icon" | "cover" | "pattern")
}

/// The Store art is language independent: the icon holds no words at all,
/// and the cover carries the game's name in both languages.
pub fn draw(view: &View, scene: &str, time: f32) {
    match scene {
        "icon" => icon(view, time),
        "cover" => cover(view, time),
        "pattern" => pattern(view),
        _ => {}
    }
}

/// The pattern needs its own frame buffer: the window's pixels are always
/// opaque, so a tile with transparency can only come from a render texture.
pub fn write_tile(path: &str, w: i32, h: i32) {
    let zoom = (h as f32 / H).min(w as f32 / FIELD_W).max(0.05);
    let view = View {
        w: w as f32 / zoom,
        h: H,
        zoom,
        px: zoom,
        fx: (w as f32 / zoom - FIELD_W) / 2.0,
        fy: 0.0,
    };
    unsafe {
        let target = ffi::LoadRenderTexture(w, h);
        ffi::BeginTextureMode(target);
        ffi::ClearBackground(fade(rgb(art::BG), 0.0));
        ffi::BeginMode2D(gfx::camera(view, (0.0, 0.0)));
        pattern(&view);
        ffi::EndMode2D();
        ffi::EndTextureMode();
        let mut image = ffi::LoadImageFromTexture(target.texture);
        ffi::ImageFormat(&mut image, ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32);
        if let Ok(c) = CString::new(path) {
            ffi::ExportImage(image, c.as_ptr());
        }
        ffi::UnloadImage(image);
        ffi::UnloadRenderTexture(target);
    }
}

fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    (x & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// Dust and stars, so a flat gradient still reads as space.
fn stars(view: &View, count: u32, seed: u32) {
    for i in 0..count {
        let x = hash(i * 3 + seed) * view.w;
        let y = hash(i * 7 + seed * 5) * view.h;
        let r = 0.6 + hash(i * 11 + seed) * 1.3;
        let a = 0.15 + hash(i * 13 + seed * 3) * 0.5;
        let c = match i % 5 {
            0 => art::CYAN,
            1 => art::MAGENTA,
            2 => art::VIOLET,
            _ => 0xFFFFFF,
        };
        gfx::circle(x, y, r, fade(rgb(c), a));
    }
}

/// Broad light shafts from behind the subject.
fn rays(view: &View, cx: f32, cy: f32, count: u32, color: u32, alpha: f32) {
    gfx::additive(|| {
        for i in 0..count {
            let a = i as f32 / count as f32 * std::f32::consts::TAU + 0.4;
            let long = view.w.max(view.h) * 0.9;
            let x = cx + a.cos() * long;
            let y = cy + a.sin() * long;
            let side = 0.5 + hash(i * 5) * 2.0;
            gfx::line(cx + a.sin() * side, cy - a.cos() * side, x, y, 1.0 + hash(i * 9) * 2.0, fade(rgb(color), alpha));
        }
    });
}

// ---- Icon ---------------------------------------------------------------

/// A square emblem, drawn to the edges: the Store rounds it itself.
fn icon(view: &View, time: f32) {
    let (cx, cy) = (view.w / 2.0, view.h / 2.0);
    let r = view.h.min(view.w) / 2.0;
    gfx::grad_v(0.0, 0.0, view.w, view.h, rgb(0x1B0A34), rgb(0x05030C));
    stars(view, 70, 3);
    rays(view, cx, cy, 22, art::MAGENTA, 0.05);

    // Three orbit rings, the outer one broken, so the emblem turns. They sit
    // tight around the fighter: at 64 pixels the card shows an emblem, not a
    // picture, so the rings have to fall inside the label window.
    gfx::additive(|| {
        gfx::glow(cx, cy, r * 1.1, fade(rgb(art::VIOLET), 0.24));
        gfx::ring(cx, cy, r * 0.44, r * 0.448, 0.0, 360.0, fade(rgb(art::CYAN), 0.5));
        gfx::ring(cx, cy, r * 0.56, r * 0.568, 0.0, 360.0, fade(rgb(art::VIOLET), 0.36));
        for k in 0..2 {
            let a = k as f32 * 180.0 + time * 12.0;
            gfx::ring(cx, cy, r * 0.68, r * 0.685, a, a + 96.0, fade(rgb(art::MAGENTA), 0.7));
            gfx::ring(cx, cy, r * 0.68, r * 0.685, a + 180.0, a + 216.0, fade(rgb(art::CYAN), 0.5));
        }
        // The heat under the fighter.
        gfx::glow(cx, cy + r * 0.1, r * 0.4, fade(rgb(0xFF4FD8), 0.3));
    });

    // The fighter, nose up, filling half the square so it survives the
    // drop to a 64 pixel card.
    let ship = &data::SHIPS[0];
    let thrust = 0.75 + 0.25 * (time * 9.0).sin();
    art::ship(ship, cx, cy - r * 0.02, r * 0.022, thrust, 0.0);
}

// ---- Cover --------------------------------------------------------------

fn cover(view: &View, time: f32) {
    let cx = view.w / 2.0;
    gfx::grad_v(0.0, 0.0, view.w, view.h, rgb(0x150826), rgb(0x05030C));
    stars(view, 130, 31);
    rays(view, cx, view.h * 0.55, 30, art::VIOLET, 0.045);

    // The city the squadron leaves behind, along the bottom edge.
    let base = view.h - 46.0;
    let mut x = -8.0;
    let mut i = 0u32;
    while x < view.w + 8.0 {
        let w = 14.0 + hash(i * 5 + 3) * 26.0;
        let h = 16.0 + hash(i * 9 + 7) * 64.0;
        let accent = match i % 4 {
            0 => art::MAGENTA,
            1 => art::CYAN,
            2 => art::VIOLET,
            _ => art::YELLOW,
        };
        gfx::rect(x, base - h, w, h, fade(rgb(art::INK), 0.96));
        gfx::rect(x, base - h, w, 1.5, fade(rgb(accent), 0.7));
        let lit = 1 + (hash(i * 17 + 11) * 4.0) as u32;
        for k in 0..lit {
            let wx = x + 3.0 + hash(i * 31 + k * 7) * (w - 6.0).max(1.0);
            let wy = base - h + 6.0 + hash(i * 37 + k * 13) * (h - 11.0).max(1.0);
            let blink = 0.3 + 0.35 * (time * (1.2 + hash(i + k) * 2.5) + hash(i * 3 + k)).sin();
            gfx::rect(wx, wy, 2.0, 2.0, fade(rgb(accent), blink));
        }
        x += w + 3.0;
        i += 1;
    }
    gfx::grad_v(0.0, base, view.w, view.h - base, fade(rgb(art::BG), 0.0), fade(rgb(art::BG), 0.95));
    gfx::additive(|| {
        gfx::glow(cx, base, view.w * 0.7, fade(rgb(art::MAGENTA), 0.2));
    });
    gfx::rect(0.0, base - 1.0, view.w, 2.0, fade(rgb(art::MAGENTA), 0.9));
    gfx::rect(0.0, base - 4.0, view.w, 8.0, fade(rgb(art::MAGENTA), 0.2));

    // Air rushing down the frame.
    gfx::additive(|| {
        for k in 0..44u32 {
            let sx = hash(k * 13 + 5) * view.w;
            let len = 20.0 + hash(k * 7 + 1) * 70.0;
            let speed = 260.0 + hash(k * 3 + 2) * 420.0;
            let span = view.h + len;
            let sy = (hash(k * 11 + 9) * span - time * speed).rem_euclid(span) - len;
            let edge = (sx - cx).abs() / (view.w / 2.0);
            let c = if k % 3 == 0 { art::MAGENTA } else { art::CYAN };
            gfx::line(sx, sy, sx, sy + len, 1.0, fade(rgb(c), 0.06 + 0.18 * edge));
        }
    });

    // The title, stacked in the free corner so the picture keeps the middle.
    let (tx, ty) = (40.0, 82.0);
    gfx::additive(|| gfx::glow(tx + 130.0, ty + 18.0, 210.0, fade(rgb(art::MAGENTA), 0.2)));
    gfx::text_glow("NEON SKIES", tx, ty, 42.0, rgb(0xFFFFFF), fade(rgb(art::MAGENTA), 0.9), Align::Left);
    gfx::text("霓虹空战", tx + 2.0, ty + 54.0, 17.0, fade(rgb(art::CYAN), 0.95), Align::Left);
    gfx::rect(tx + 2.0, ty + 80.0, 146.0, 1.6, fade(rgb(art::CYAN), 0.6));

    // The fighter, climbing out of the city.
    let (ship, sx, sy, scale) = (&data::SHIPS[3], cx + 26.0, view.h * 0.58, 3.6);
    gfx::additive(|| {
        for k in 0..3 {
            let t = (time * 0.5 + k as f32 / 3.0).fract();
            let rr = 20.0 + t * 220.0;
            gfx::ring(sx, sy, rr, rr + 1.6, 0.0, 360.0, fade(rgb(ship.color), 0.42 * (1.0 - t)));
        }
        gfx::glow(sx, sy + 38.0, 156.0, fade(rgb(ship.color), 0.2));
    });
    art::ship(ship, sx, sy, scale, 0.85, 0.0);

    // Tracers leaving the guns, so the cover says what the game is.
    gfx::additive(|| {
        for k in 0..20u32 {
            let phase = (time * 1.6 + hash(k * 7) * 6.0).fract();
            let gx = sx + (hash(k * 3) - 0.5) * 130.0;
            let gy = sy - 42.0 - phase * (view.h * 0.9);
            let c = if k % 4 == 0 { art::YELLOW } else { art::CYAN };
            gfx::rect(gx, gy, 2.0, 9.0 + hash(k) * 8.0, fade(rgb(c), 0.55 * (1.0 - phase * 0.5)));
        }
    });

    // Two of what the fighter is up against, closing in from above.
    art::enemy(Enemy::Drone, cx - 232.0, 128.0, 0.2, 0.0, false, false);
    art::enemy(Enemy::Charger, cx + 214.0, 176.0, 0.6, 0.0, true, false);
    for (k, (bx, by)) in [(cx - 232.0, 128.0), (cx + 214.0, 176.0)].iter().enumerate() {
        for d in 0..3 {
            art::bullet(
                crate::game::BulletKind::Orb,
                bx + (d as f32 - 1.0) * 9.0,
                by + 26.0 + d as f32 * 12.0,
                3.0,
                k as f32,
            );
        }
    }

    // The line that says what the game has in it.
    gfx::text("33 STAGES · 10 FIGHTERS · ENDLESS", 26.0, view.h - 26.0, 12.0, fade(rgb(art::TEXT), 0.85), Align::Left);
}

// ---- Pattern ------------------------------------------------------------

/// A seamless 512 tile with transparency: a quiet motif of neon glyphs the
/// Store lays over the cartridge colour.
fn pattern(view: &View) {
    let cell = 60.0;
    let cols = (view.w / cell).ceil() as u32 + 1;
    let rows = (view.h / cell).ceil() as u32 + 1;
    let glyph = |n: u32, x: f32, y: f32| {
        let color = match n % 3 {
            0 => art::CYAN,
            1 => art::MAGENTA,
            _ => art::VIOLET,
        };
        match (n / 3) % 4 {
            0 => {
                gfx::poly_line(&[(x - 5.0, y + 5.0), (x, y - 5.0), (x + 5.0, y + 5.0)], 1.4, fade(rgb(color), 0.9));
            }
            1 => {
                gfx::ring(x, y, 4.2, 5.6, 0.0, 360.0, fade(rgb(color), 0.85));
            }
            2 => {
                gfx::rect(x - 0.8, y - 6.0, 1.6, 12.0, fade(rgb(color), 0.85));
                gfx::rect(x - 6.0, y - 0.8, 12.0, 1.6, fade(rgb(color), 0.85));
            }
            _ => {
                for k in 0..3 {
                    gfx::circle(x + (k as f32 - 1.0) * 4.0, y, 1.3, fade(rgb(color), 0.9));
                }
            }
        }
    };
    for row in 0..rows {
        for col in 0..cols {
            let n = row * cols + col;
            // Half the cells stay empty, so the tile never looks woven.
            if hash(n * 7 + 5) < 0.42 {
                continue;
            }
            let x = col as f32 * cell + cell / 2.0;
            let y = row as f32 * cell + cell / 2.0;
            glyph(n, x, y);
        }
    }
    // A faint grid, aligned to the cell so the seams never show.
    let grid = fade(rgb(art::VIOLET), 0.22);
    let mut gx = 0.0;
    while gx <= view.w {
        gfx::rect(gx, 0.0, 1.0, view.h, grid);
        gx += cell;
    }
    let mut gy = 0.0;
    while gy <= view.h {
        gfx::rect(0.0, gy, view.w, 1.0, grid);
        gy += cell;
    }
}
