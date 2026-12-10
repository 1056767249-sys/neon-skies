//! Short-lived decoration: sparks, shards of debris, shockwaves, floating
//! numbers and screen shake. Drawn in playfield coordinates.

use crate::gfx::{self, fade, rgb, Align};
use raylib_sys::Color;

/// What a particle looks like. Each kind has its own sound when it is
/// spawned in bulk, so the audio layer can tell them apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A small bright dot flying outward: a bullet hitting armor.
    Spark,
    /// A longer streak: a bullet deflected or a ship breaking apart.
    Streak,
    /// A glowing ring that expands and fades: an explosion or a nova.
    Shock,
    /// A square of debris tumbling away.
    Debris,
    /// A rising mote: a pickup or a charge.
    Mote,
    /// A soft smoke puff.
    Smoke,
}

pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max: f32,
    pub size: f32,
    pub kind: Kind,
    pub color: Color,
    /// Radians per second, for debris.
    pub spin: f32,
    pub angle: f32,
}

pub struct Floater {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub color: Color,
    pub size: f32,
    pub life: f32,
    pub max: f32,
}

#[derive(Default)]
pub struct Fx {
    pub particles: Vec<Particle>,
    pub floaters: Vec<Floater>,
    /// Seconds of shake left and how strong it is.
    shake_time: f32,
    shake_power: f32,
    /// Whether the player wants shake at all.
    pub shake_enabled: bool,
    /// A full-screen flash, 0 to 1, for bombs and boss deaths.
    pub flash: f32,
    pub flash_color: Color,
    pub time: f32,
}

/// At most this many particles are alive at once, so a long fight on a
/// handheld never slows down.
const MAX_PARTICLES: usize = 420;

/// How many may live at once: each one is a draw call, and a small screen
/// has little room for either.
fn cap() -> usize {
    match crate::gfx::quality() {
        crate::gfx::HIGH => MAX_PARTICLES,
        crate::gfx::MEDIUM => 260,
        _ => 120,
    }
}

impl Fx {
    pub fn clear(&mut self) {
        self.particles.clear();
        self.floaters.clear();
        self.shake_time = 0.0;
        self.flash = 0.0;
    }

    pub fn spark(&mut self, x: f32, y: f32, color: Color, count: u32, speed: f32) {
        self.burst(x, y, color, count, speed, Kind::Spark, 0.35, 2.0);
    }

    pub fn streaks(&mut self, x: f32, y: f32, color: Color, count: u32, speed: f32) {
        self.burst(x, y, color, count, speed, Kind::Streak, 0.5, 2.4);
    }

    pub fn debris(&mut self, x: f32, y: f32, color: Color, count: u32, speed: f32) {
        self.burst(x, y, color, count, speed, Kind::Debris, 0.9, 4.0);
    }

    pub fn motes(&mut self, x: f32, y: f32, color: Color, count: u32) {
        self.burst(x, y, color, count, 40.0, Kind::Mote, 0.7, 2.2);
    }

    pub fn smoke(&mut self, x: f32, y: f32, count: u32) {
        self.burst(x, y, rgb(0x8090A8), count, 26.0, Kind::Smoke, 0.9, 7.0);
    }

    /// A ring that expands to `radius` over its life.
    pub fn shock(&mut self, x: f32, y: f32, radius: f32, color: Color, life: f32) {
        self.push(Particle {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            life,
            max: life,
            size: radius,
            kind: Kind::Shock,
            color,
            spin: 0.0,
            angle: 0.0,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn burst(&mut self, x: f32, y: f32, color: Color, count: u32, speed: f32, kind: Kind, life: f32, size: f32) {
        for i in 0..count {
            // A golden-angle spread gives an even fan without needing a
            // random source, so effects look the same every time.
            let a = i as f32 * 2.399_963 + self.time * 3.1;
            let s = speed * (0.55 + 0.45 * ((i * 7) % 5) as f32 / 4.0);
            let l = life * (0.7 + 0.3 * ((i * 3) % 4) as f32 / 3.0);
            self.push(Particle {
                x,
                y,
                vx: a.cos() * s,
                vy: a.sin() * s,
                life: l,
                max: l,
                size,
                kind,
                color,
                spin: if kind == Kind::Debris { 6.0 + (i % 5) as f32 * 2.0 } else { 0.0 },
                angle: a,
            });
        }
    }

    fn push(&mut self, p: Particle) {
        if self.particles.len() >= cap() {
            // Drop the oldest, which is the one least worth drawing. The
            // list has no order to keep, so the last takes its place.
            self.particles.swap_remove(0);
        }
        self.particles.push(p);
    }

    pub fn floater(&mut self, x: f32, y: f32, text: &str, color: Color, size: f32) {
        if self.floaters.len() > 40 {
            self.floaters.remove(0);
        }
        self.floaters.push(Floater { x, y, text: text.to_string(), color, size, life: 0.9, max: 0.9 });
    }

    pub fn shake(&mut self, power: f32, time: f32) {
        if !self.shake_enabled {
            return;
        }
        self.shake_power = self.shake_power.max(power);
        self.shake_time = self.shake_time.max(time);
    }

    pub fn flash_now(&mut self, color: Color, strength: f32) {
        self.flash = self.flash.max(strength);
        self.flash_color = color;
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        self.shake_time = (self.shake_time - dt).max(0.0);
        if self.shake_time <= 0.0 {
            self.shake_power = 0.0;
        }
        self.flash = (self.flash - dt * 2.6).max(0.0);
        for p in self.particles.iter_mut() {
            p.life -= dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.angle += p.spin * dt;
            // Drag slows sparks quickly; smoke drifts upward.
            let drag = match p.kind {
                Kind::Smoke => 1.2,
                Kind::Mote => 2.0,
                Kind::Shock => 0.0,
                _ => 3.2,
            };
            let k = (-drag * dt).exp();
            p.vx *= k;
            p.vy *= k;
            if p.kind == Kind::Mote {
                p.vy -= 60.0 * dt;
            }
        }
        self.particles.retain(|p| p.life > 0.0);
        for f in self.floaters.iter_mut() {
            f.life -= dt;
            f.y -= 26.0 * dt;
        }
        self.floaters.retain(|f| f.life > 0.0);
    }

    /// This frame's shake offset, in logical units.
    pub fn offset(&self) -> (f32, f32) {
        if self.shake_time <= 0.0 || !self.shake_enabled {
            return (0.0, 0.0);
        }
        let t = self.time * 47.0;
        let k = self.shake_power * (self.shake_time / 0.35).min(1.0);
        (t.sin() * k, (t * 1.3).cos() * k)
    }

    /// Draws every particle. `ox` and `oy` place the playfield on screen.
    pub fn draw(&self, ox: f32, oy: f32) {
        let cheap = crate::gfx::quality() == crate::gfx::LOW;
        for p in &self.particles {
            // At the lowest budget only what the eye follows: sparks and
            // debris that say something happened.
            if cheap && matches!(p.kind, Kind::Mote | Kind::Smoke) {
                continue;
            }
            let t = (p.life / p.max).clamp(0.0, 1.0);
            let (x, y) = (ox + p.x, oy + p.y);
            match p.kind {
                Kind::Spark => {
                    gfx::circle(x, y, p.size * (0.4 + 0.6 * t), fade(p.color, t));
                }
                Kind::Streak => {
                    let len = p.size * 3.5;
                    let (dx, dy) = (p.vx, p.vy);
                    let l = dx.hypot(dy).max(0.001);
                    gfx::line(x, y, x - dx / l * len, y - dy / l * len, p.size * 0.6, fade(p.color, t));
                }
                Kind::Shock => {
                    let r = p.size * (1.0 - t * t);
                    gfx::ring(x, y, r * 0.86, r, 0.0, 360.0, fade(p.color, t));
                    gfx::ring(x, y, r * 0.6, r * 0.66, 0.0, 360.0, fade(p.color, t * 0.5));
                }
                Kind::Debris => {
                    gfx::transformed(x, y, p.angle.to_degrees(), 1.0, 1.0, || {
                        gfx::rect(-p.size / 2.0, -p.size / 2.0, p.size, p.size * 0.6, fade(p.color, t));
                    });
                }
                Kind::Mote => {
                    gfx::circle(x, y, p.size * t, fade(p.color, t));
                }
                Kind::Smoke => {
                    gfx::circle(x, y, p.size * (1.6 - t * 0.6), fade(p.color, t * 0.45));
                }
            }
        }
        for f in &self.floaters {
            let t = (f.life / f.max).clamp(0.0, 1.0);
            gfx::text(&f.text, ox + f.x, oy + f.y, f.size, fade(f.color, t.min(1.0)), Align::Center);
        }
    }

    /// The full-screen flash, drawn over everything.
    pub fn draw_flash(&self, w: f32, h: f32) {
        if self.flash > 0.0 {
            gfx::rect(0.0, 0.0, w, h, fade(self.flash_color, self.flash.min(1.0) * 0.55));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particles_expire() {
        let mut fx = Fx::default();
        fx.spark(10.0, 10.0, rgb(0xFFFFFF), 12, 80.0);
        assert_eq!(fx.particles.len(), 12);
        for _ in 0..120 {
            fx.update(1.0 / 60.0);
        }
        assert!(fx.particles.is_empty(), "particles should fade out");
    }

    #[test]
    fn the_particle_count_is_capped() {
        let mut fx = Fx::default();
        for _ in 0..100 {
            fx.spark(0.0, 0.0, rgb(0xFFFFFF), 20, 50.0);
        }
        assert!(fx.particles.len() <= MAX_PARTICLES, "got {}", fx.particles.len());
    }

    #[test]
    fn shake_needs_time_and_can_be_switched_off() {
        let mut fx = Fx { shake_enabled: true, ..Fx::default() };
        fx.shake(4.0, 0.3);
        assert!(fx.offset() != (0.0, 0.0));
        for _ in 0..60 {
            fx.update(1.0 / 60.0);
        }
        assert_eq!(fx.offset(), (0.0, 0.0), "shake ends");

        fx.shake_enabled = false;
        fx.shake(4.0, 0.3);
        assert_eq!(fx.offset(), (0.0, 0.0), "shake off means no offset");
    }

    #[test]
    fn the_flash_fades() {
        let mut fx = Fx::default();
        fx.flash_now(rgb(0xFFFFFF), 1.0);
        assert!(fx.flash > 0.9);
        for _ in 0..120 {
            fx.update(1.0 / 60.0);
        }
        assert_eq!(fx.flash, 0.0);
    }

    #[test]
    fn floaters_rise_and_expire() {
        let mut fx = Fx::default();
        fx.floater(5.0, 50.0, "+10", rgb(0xFFFFFF), 12.0);
        let y0 = fx.floaters[0].y;
        fx.update(0.2);
        assert!(fx.floaters[0].y < y0, "a floater rises");
        for _ in 0..120 {
            fx.update(1.0 / 60.0);
        }
        assert!(fx.floaters.is_empty());
    }

    #[test]
    fn clear_empties_everything() {
        let mut fx = Fx::default();
        fx.spark(0.0, 0.0, rgb(0xFFFFFF), 5, 50.0);
        fx.floater(0.0, 0.0, "x", rgb(0xFFFFFF), 10.0);
        fx.shake(3.0, 1.0);
        fx.clear();
        assert!(fx.particles.is_empty() && fx.floaters.is_empty());
        assert_eq!(fx.offset(), (0.0, 0.0));
    }
}
