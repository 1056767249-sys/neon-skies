//! Every sound in the game, synthesised in code at start-up: the music and
//! one sound for each kind of shot, bullet, kill, hit and pickup. Nothing is
//! loaded from a file, so there is no asset to license.
//!
//! The sounds are short 16-bit mono buffers played through raylib. Music is
//! a looped buffer that is restarted when it runs out.

use crate::data::{Gun, Rarity};
use crate::gfx::rgb;
use crate::levels::{Enemy, Pattern};
use raylib_sys::{self as ffi, Color, Sound, Wave};

const RATE: u32 = 22050;

/// The waveform a recipe is built from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Osc {
    Sine,
    Square,
    Saw,
    Triangle,
    /// Sine with a strong second harmonic: a brighter, bell-like tone.
    Bell,
}

/// How one sound is made.
#[derive(Clone, Copy)]
struct Recipe {
    osc: Osc,
    /// The pitch at the start and at the end, in hertz.
    from: f32,
    to: f32,
    /// Seconds.
    dur: f32,
    /// How much white noise is mixed in, 0 to 1.
    noise: f32,
    /// How quickly the sound dies away: higher is shorter.
    decay: f32,
    /// Vibrato depth, as a fraction of the pitch.
    wobble: f32,
    /// Volume, 0 to 1.
    vol: f32,
    /// A second tone a fifth above, mixed in, for a chord-like shot.
    fifth: f32,
}

impl Recipe {
    const fn new(osc: Osc, from: f32, to: f32, dur: f32) -> Recipe {
        Recipe { osc, from, to, dur, noise: 0.0, decay: 4.0, wobble: 0.0, vol: 0.5, fifth: 0.0 }
    }
    const fn noise(mut self, n: f32) -> Recipe {
        self.noise = n;
        self
    }
    const fn decay(mut self, d: f32) -> Recipe {
        self.decay = d;
        self
    }
    const fn wobble(mut self, w: f32) -> Recipe {
        self.wobble = w;
        self
    }
    const fn vol(mut self, v: f32) -> Recipe {
        self.vol = v;
        self
    }
    const fn fifth(mut self, f: f32) -> Recipe {
        self.fifth = f;
        self
    }
}

/// A tiny deterministic noise source, so a sound is the same every run.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
    }
}

fn sample(osc: Osc, phase: f32) -> f32 {
    let p = phase.fract();
    match osc {
        Osc::Sine => (p * std::f32::consts::TAU).sin(),
        Osc::Square => {
            if p < 0.5 {
                0.6
            } else {
                -0.6
            }
        }
        Osc::Saw => 2.0 * p - 1.0,
        Osc::Triangle => 4.0 * (p - 0.5).abs() - 1.0,
        Osc::Bell => (p * std::f32::consts::TAU).sin() * 0.7 + (p * std::f32::consts::TAU * 2.0).sin() * 0.3,
    }
}

/// Renders a recipe into samples, -1 to 1.
fn render(r: Recipe) -> Vec<f32> {
    let n = (r.dur * RATE as f32) as usize;
    let mut out = Vec::with_capacity(n);
    let mut noise = Noise(0x2545_F491);
    let mut phase = 0.0;
    let mut phase2 = 0.0;
    for i in 0..n {
        let t = i as f32 / n.max(1) as f32;
        let pitch = r.from + (r.to - r.from) * t;
        let wob = if r.wobble > 0.0 { 1.0 + r.wobble * (t * 34.0).sin() } else { 1.0 };
        phase += pitch * wob / RATE as f32;
        phase2 += pitch * wob * 1.5 / RATE as f32;
        let mut s = sample(r.osc, phase);
        if r.fifth > 0.0 {
            s = s * (1.0 - r.fifth) + sample(r.osc, phase2) * r.fifth;
        }
        if r.noise > 0.0 {
            s = s * (1.0 - r.noise) + noise.next() * r.noise;
        }
        // A short attack stops a click, then the sound decays.
        let attack = (i as f32 / (0.004 * RATE as f32)).min(1.0);
        let env = attack * (-r.decay * t).exp();
        out.push(s * env * r.vol);
    }
    out
}

/// Renders a whole sound to 16-bit samples with a short fade at the end.
fn pcm(r: Recipe) -> Vec<i16> {
    let mut v = render(r);
    let n = v.len();
    let fade = (n / 8).max(1);
    for (i, s) in v.iter_mut().enumerate() {
        if i + fade >= n {
            *s *= (n - i) as f32 / fade as f32;
        }
    }
    v.into_iter().map(|s| (s.clamp(-1.0, 1.0) * 32000.0) as i16).collect()
}

/// Builds a raylib sound from samples. The samples are copied by raylib.
fn sound_from(samples: &[i16]) -> Sound {
    let mut data = samples.to_vec();
    let wave = Wave {
        frameCount: data.len() as u32,
        sampleRate: RATE,
        sampleSize: 16,
        channels: 1,
        data: data.as_mut_ptr() as *mut std::ffi::c_void,
    };
    unsafe { ffi::LoadSoundFromWave(wave) }
}

/// Every one-shot sound the game can play.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sfx {
    UiMove,
    UiOk,
    UiBack,
    UiError,
    Launch,
    /// A fighter's main gun.
    Gun(Gun),
    SideWingman,
    SideMine,
    SideMissile,
    SideDrone,
    SidePulse,
    /// An enemy's bullet pattern.
    Pattern(Pattern),
    Hit,
    Crit,
    /// An enemy destroyed.
    Kill(Enemy),
    BossPhase,
    BossDown,
    ShieldHit,
    ShieldBreak,
    HullHit,
    Down,
    Revived,
    Bomb,
    Shard,
    /// A module dropped, by rarity.
    Module(Rarity),
    Graze,
    Combo,
    WaveIn,
    StageClear,
    Warning,
    TimeUp,
    ComboLost,
    Upgrade,
    RiftEnter,
}

impl Sfx {
    fn index(self) -> usize {
        match self {
            Sfx::UiMove => 0,
            Sfx::UiOk => 1,
            Sfx::UiBack => 2,
            Sfx::UiError => 3,
            Sfx::Launch => 4,
            Sfx::Gun(g) => 5 + gun_index(g),
            Sfx::SideWingman => 15,
            Sfx::SideMine => 16,
            Sfx::SideMissile => 17,
            Sfx::SideDrone => 18,
            Sfx::SidePulse => 19,
            Sfx::Pattern(p) => 20 + pattern_index(p),
            Sfx::Hit => 28,
            Sfx::Crit => 29,
            Sfx::Kill(e) => 30 + enemy_index(e),
            Sfx::BossPhase => 46,
            Sfx::BossDown => 47,
            Sfx::ShieldHit => 48,
            Sfx::ShieldBreak => 49,
            Sfx::HullHit => 50,
            Sfx::Down => 51,
            Sfx::Revived => 52,
            Sfx::Bomb => 53,
            Sfx::Shard => 54,
            Sfx::Module(r) => 55 + rarity_index(r),
            Sfx::Graze => 59,
            Sfx::Combo => 60,
            Sfx::WaveIn => 61,
            Sfx::StageClear => 62,
            Sfx::Warning => 63,
            Sfx::TimeUp => 64,
            Sfx::ComboLost => 65,
            Sfx::Upgrade => 66,
            Sfx::RiftEnter => 67,
        }
    }
}

const SFX_COUNT: usize = 68;

fn gun_index(g: Gun) -> usize {
    Gun::ALL.iter().position(|x| *x == g).unwrap_or(0)
}

fn pattern_index(p: Pattern) -> usize {
    Pattern::ALL.iter().position(|x| *x == p).unwrap_or(0)
}

fn enemy_index(e: Enemy) -> usize {
    Enemy::ALL.iter().position(|x| *x == e).unwrap_or(0)
}

fn rarity_index(r: Rarity) -> usize {
    Rarity::ALL.iter().position(|x| *x == r).unwrap_or(0)
}

/// The recipe for each sound. Every entry is different, so each event is
/// told apart by ear.
fn recipe(s: Sfx) -> Recipe {
    match s {
        // Interface: short, soft, high.
        Sfx::UiMove => Recipe::new(Osc::Triangle, 660.0, 720.0, 0.05).vol(0.30).decay(6.0),
        Sfx::UiOk => Recipe::new(Osc::Bell, 660.0, 990.0, 0.14).vol(0.36).decay(4.0).fifth(0.3),
        Sfx::UiBack => Recipe::new(Osc::Triangle, 520.0, 340.0, 0.12).vol(0.32).decay(5.0),
        Sfx::UiError => Recipe::new(Osc::Square, 160.0, 120.0, 0.2).vol(0.30).decay(4.0),
        Sfx::Launch => Recipe::new(Osc::Saw, 110.0, 660.0, 0.7).vol(0.36).decay(2.0).noise(0.15),
        // Each gun has its own voice: the pitch and the waveform differ.
        Sfx::Gun(Gun::Twin) => Recipe::new(Osc::Square, 880.0, 620.0, 0.07).vol(0.20).decay(7.0),
        Sfx::Gun(Gun::Spread) => Recipe::new(Osc::Triangle, 1040.0, 700.0, 0.08).vol(0.20).decay(6.0).noise(0.2),
        Sfx::Gun(Gun::Cannon) => Recipe::new(Osc::Saw, 240.0, 90.0, 0.22).vol(0.34).decay(4.0).noise(0.35),
        Sfx::Gun(Gun::Beam) => Recipe::new(Osc::Sine, 1320.0, 1380.0, 0.06).vol(0.16).decay(5.0).fifth(0.4),
        Sfx::Gun(Gun::Seeker) => Recipe::new(Osc::Bell, 760.0, 1180.0, 0.12).vol(0.20).decay(5.0),
        Sfx::Gun(Gun::Pierce) => Recipe::new(Osc::Saw, 1500.0, 900.0, 0.06).vol(0.18).decay(8.0),
        Sfx::Gun(Gun::Burst) => Recipe::new(Osc::Square, 420.0, 180.0, 0.16).vol(0.24).decay(5.0).noise(0.25),
        Sfx::Gun(Gun::Ring) => Recipe::new(Osc::Sine, 520.0, 780.0, 0.16).vol(0.22).decay(4.0).fifth(0.5),
        Sfx::Gun(Gun::Needle) => Recipe::new(Osc::Square, 1900.0, 1500.0, 0.05).vol(0.22).decay(5.0),
        Sfx::Gun(Gun::Arc) => Recipe::new(Osc::Triangle, 620.0, 460.0, 0.12).vol(0.22).decay(5.0).wobble(0.05),
        // Side weapons.
        Sfx::SideWingman => Recipe::new(Osc::Triangle, 980.0, 820.0, 0.07).vol(0.16).decay(7.0),
        Sfx::SideMine => Recipe::new(Osc::Sine, 200.0, 140.0, 0.16).vol(0.24).decay(4.0),
        Sfx::SideMissile => Recipe::new(Osc::Saw, 300.0, 700.0, 0.24).vol(0.20).decay(3.0).noise(0.3),
        Sfx::SideDrone => Recipe::new(Osc::Bell, 1400.0, 1000.0, 0.1).vol(0.16).decay(6.0),
        Sfx::SidePulse => Recipe::new(Osc::Sine, 180.0, 720.0, 0.4).vol(0.30).decay(3.0).fifth(0.4),
        // Each bullet pattern sounds different, so the player hears what is
        // coming before seeing it.
        Sfx::Pattern(Pattern::Aimed) => Recipe::new(Osc::Square, 380.0, 300.0, 0.08).vol(0.14).decay(6.0),
        Sfx::Pattern(Pattern::Fan) => Recipe::new(Osc::Triangle, 460.0, 320.0, 0.11).vol(0.14).decay(5.0),
        Sfx::Pattern(Pattern::Ring) => Recipe::new(Osc::Sine, 300.0, 240.0, 0.16).vol(0.16).decay(4.0).fifth(0.3),
        Sfx::Pattern(Pattern::Spiral) => Recipe::new(Osc::Saw, 520.0, 420.0, 0.07).vol(0.11).decay(6.0),
        Sfx::Pattern(Pattern::Column) => Recipe::new(Osc::Square, 220.0, 260.0, 0.14).vol(0.13).decay(4.0),
        Sfx::Pattern(Pattern::Curve) => Recipe::new(Osc::Bell, 700.0, 480.0, 0.14).vol(0.14).decay(4.0).wobble(0.08),
        Sfx::Pattern(Pattern::Lance) => Recipe::new(Osc::Saw, 1600.0, 500.0, 0.09).vol(0.15).decay(6.0),
        Sfx::Pattern(Pattern::Orb) => Recipe::new(Osc::Sine, 140.0, 200.0, 0.2).vol(0.18).decay(3.0).wobble(0.04),
        // Hits.
        Sfx::Hit => Recipe::new(Osc::Square, 1200.0, 800.0, 0.045).vol(0.20).decay(6.0).noise(0.3),
        Sfx::Crit => Recipe::new(Osc::Bell, 1500.0, 2100.0, 0.09).vol(0.16).decay(6.0),
        // Kills, one voice per enemy.
        Sfx::Kill(Enemy::Drone) => Recipe::new(Osc::Square, 300.0, 90.0, 0.16).vol(0.20).decay(4.0).noise(0.4),
        Sfx::Kill(Enemy::Weaver) => Recipe::new(Osc::Triangle, 380.0, 110.0, 0.18).vol(0.20).decay(4.0).noise(0.35),
        Sfx::Kill(Enemy::Turret) => Recipe::new(Osc::Saw, 220.0, 70.0, 0.26).vol(0.24).decay(3.5).noise(0.45),
        Sfx::Kill(Enemy::Charger) => Recipe::new(Osc::Square, 500.0, 120.0, 0.14).vol(0.20).decay(5.0).noise(0.3),
        Sfx::Kill(Enemy::Spinner) => Recipe::new(Osc::Saw, 640.0, 140.0, 0.2).vol(0.20).decay(4.0).noise(0.3),
        Sfx::Kill(Enemy::Brute) => Recipe::new(Osc::Saw, 160.0, 40.0, 0.42).vol(0.32).decay(3.0).noise(0.5),
        Sfx::Kill(Enemy::Warden) => Recipe::new(Osc::Bell, 900.0, 200.0, 0.34).vol(0.24).decay(3.0).noise(0.25),
        Sfx::Kill(Enemy::Splitter) => Recipe::new(Osc::Square, 420.0, 840.0, 0.2).vol(0.20).decay(4.0).noise(0.2),
        Sfx::Kill(Enemy::Lancer) => Recipe::new(Osc::Saw, 900.0, 180.0, 0.13).vol(0.20).decay(5.5).noise(0.25),
        Sfx::Kill(Enemy::Bomber) => Recipe::new(Osc::Sine, 180.0, 45.0, 0.34).vol(0.30).decay(2.6).noise(0.55),
        Sfx::Kill(Enemy::Hunter) => Recipe::new(Osc::Triangle, 740.0, 260.0, 0.19).vol(0.21).decay(4.5).wobble(0.06),
        Sfx::Kill(Enemy::Wisp) => Recipe::new(Osc::Bell, 1300.0, 1900.0, 0.12).vol(0.17).decay(6.0),
        Sfx::Kill(Enemy::Prism) => Recipe::new(Osc::Triangle, 1080.0, 1560.0, 0.15).vol(0.18).decay(5.0).wobble(0.05),
        Sfx::Kill(Enemy::Crawler) => Recipe::new(Osc::Square, 240.0, 60.0, 0.28).vol(0.26).decay(3.2).noise(0.5),
        Sfx::Kill(Enemy::Gyre) => Recipe::new(Osc::Saw, 520.0, 90.0, 0.3).vol(0.28).decay(2.8).noise(0.35).wobble(0.1),
        Sfx::Kill(Enemy::Falcon) => Recipe::new(Osc::Bell, 820.0, 240.0, 0.16).vol(0.2).decay(5.5).fifth(0.3),
        Sfx::BossPhase => Recipe::new(Osc::Saw, 90.0, 360.0, 0.6).vol(0.34).decay(2.0).noise(0.2).wobble(0.06),
        Sfx::BossDown => Recipe::new(Osc::Saw, 400.0, 30.0, 1.6).vol(0.42).decay(1.6).noise(0.5).wobble(0.04),
        // The player.
        Sfx::ShieldHit => Recipe::new(Osc::Bell, 1100.0, 700.0, 0.2).vol(0.28).decay(4.0),
        Sfx::ShieldBreak => Recipe::new(Osc::Bell, 1300.0, 260.0, 0.4).vol(0.32).decay(3.0).noise(0.3),
        Sfx::HullHit => Recipe::new(Osc::Square, 180.0, 60.0, 0.3).vol(0.36).decay(3.0).noise(0.55),
        Sfx::Down => Recipe::new(Osc::Saw, 500.0, 30.0, 1.4).vol(0.42).decay(1.6).noise(0.5),
        Sfx::Revived => Recipe::new(Osc::Bell, 300.0, 1200.0, 0.8).vol(0.32).decay(2.0).fifth(0.4),
        Sfx::Bomb => Recipe::new(Osc::Sine, 60.0, 240.0, 0.9).vol(0.46).decay(2.0).noise(0.35).fifth(0.3),
        // Pickups and progress.
        Sfx::Shard => Recipe::new(Osc::Bell, 1400.0, 1900.0, 0.07).vol(0.14).decay(7.0),
        Sfx::Module(Rarity::Common) => Recipe::new(Osc::Bell, 800.0, 1000.0, 0.2).vol(0.24).decay(4.0),
        Sfx::Module(Rarity::Rare) => Recipe::new(Osc::Bell, 900.0, 1300.0, 0.26).vol(0.26).decay(3.5).fifth(0.3),
        Sfx::Module(Rarity::Epic) => Recipe::new(Osc::Bell, 1000.0, 1600.0, 0.34).vol(0.28).decay(3.0).fifth(0.4),
        Sfx::Module(Rarity::Legend) => Recipe::new(Osc::Bell, 1100.0, 2200.0, 0.5).vol(0.32).decay(2.5).fifth(0.5),
        Sfx::Graze => Recipe::new(Osc::Sine, 2400.0, 2600.0, 0.045).vol(0.14).decay(5.0),
        Sfx::Combo => Recipe::new(Osc::Bell, 700.0, 1400.0, 0.18).vol(0.22).decay(4.0).fifth(0.4),
        Sfx::WaveIn => Recipe::new(Osc::Triangle, 300.0, 500.0, 0.22).vol(0.18).decay(4.0),
        Sfx::StageClear => Recipe::new(Osc::Bell, 520.0, 1040.0, 0.6).vol(0.32).decay(2.0).fifth(0.5),
        Sfx::Warning => Recipe::new(Osc::Square, 440.0, 440.0, 0.5).vol(0.30).decay(1.5).wobble(0.12),
        Sfx::TimeUp => Recipe::new(Osc::Square, 300.0, 150.0, 0.5).vol(0.30).decay(2.0),
        Sfx::ComboLost => Recipe::new(Osc::Triangle, 500.0, 200.0, 0.2).vol(0.18).decay(4.0),
        Sfx::Upgrade => Recipe::new(Osc::Bell, 660.0, 1320.0, 0.3).vol(0.28).decay(3.0).fifth(0.4),
        Sfx::RiftEnter => Recipe::new(Osc::Saw, 80.0, 500.0, 0.9).vol(0.34).decay(1.8).noise(0.25).wobble(0.08),
    }
}

/// The music tracks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Track {
    /// The cutscene and the menus.
    Menu,
    /// A sector's battle theme.
    Battle(u32),
    /// A boss fight.
    Boss,
    /// The endless run.
    Endless,
}

/// A step sequencer: a pattern of notes played at a tempo.
struct Song {
    bpm: f32,
    /// Notes per bar step for the bass, in semitones above the root; -1 is
    /// a rest.
    bass: &'static [i32],
    /// The arpeggio, in semitones above the root.
    arp: &'static [i32],
    /// The lead, as (step within the bar, semitone, length in steps).
    lead: &'static [(u32, i32, u32)],
    /// Which steps have a kick, a snare and a hat.
    kick: &'static [u32],
    snare: &'static [u32],
    hat: &'static [u32],
    root: f32,
    bars: u32,
}

fn song(track: Track) -> Song {
    match track {
        Track::Menu => Song {
            bpm: 96.0,
            bass: &[0, -1, 0, -1, 5, -1, 5, -1, 3, -1, 3, -1, 7, -1, 7, 10],
            arp: &[0, 7, 12, 15, 12, 7, 0, 7, 3, 10, 15, 19, 15, 10, 3, 10],
            lead: &[(0, 12, 4), (4, 15, 4), (8, 19, 6), (14, 17, 2)],
            kick: &[0, 8],
            snare: &[4, 12],
            hat: &[2, 6, 10, 14],
            root: 110.0,
            bars: 4,
        },
        Track::Battle(sector) => {
            // Each sector is faster and brighter than the one before.
            let (bpm, root) = match sector {
                0 => (132.0, 110.0),
                1 => (140.0, 116.5),
                2 => (148.0, 123.5),
                _ => (156.0, 130.8),
            };
            Song {
                bpm,
                bass: &[0, 0, 12, 0, 0, 0, 10, 12, 0, 0, 12, 0, 3, 3, 5, 7],
                arp: &[0, 12, 7, 12, 15, 12, 7, 12, 0, 12, 10, 12, 17, 12, 10, 12],
                lead: &[(0, 12, 2), (2, 15, 2), (4, 19, 3), (8, 17, 2), (10, 15, 2), (12, 14, 4)],
                kick: &[0, 4, 8, 12],
                snare: &[4, 12],
                hat: &[2, 6, 10, 14],
                root,
                bars: 4,
            }
        }
        Track::Boss => Song {
            bpm: 168.0,
            bass: &[0, 0, 0, 12, 0, 0, 13, 12, 0, 0, 0, 12, 6, 6, 5, 3],
            arp: &[0, 6, 12, 18, 12, 6, 0, 6, 0, 5, 12, 17, 12, 5, 0, 5],
            lead: &[(0, 24, 2), (2, 18, 2), (4, 19, 2), (6, 24, 2), (8, 25, 3), (12, 22, 4)],
            kick: &[0, 3, 6, 8, 11, 14],
            snare: &[4, 12],
            hat: &[1, 3, 5, 7, 9, 11, 13, 15],
            root: 98.0,
            bars: 4,
        },
        Track::Endless => Song {
            bpm: 160.0,
            bass: &[0, 12, 0, 12, 7, 12, 7, 12, 5, 12, 5, 12, 3, 12, 3, 10],
            arp: &[0, 7, 12, 19, 12, 7, 0, 7, 5, 12, 17, 24, 17, 12, 5, 12],
            lead: &[(0, 19, 2), (2, 24, 2), (4, 22, 2), (6, 19, 2), (8, 17, 3), (12, 15, 4)],
            kick: &[0, 4, 8, 12, 14],
            snare: &[4, 12],
            hat: &[2, 6, 10, 14],
            root: 116.5,
            bars: 4,
        },
    }
}

/// Semitones above the root as a frequency.
fn note(root: f32, semitones: i32) -> f32 {
    root * 2f32.powf(semitones as f32 / 12.0)
}

/// Renders a whole track into samples. The loop is seamless because the
/// last bar leads back into the first.
fn render_song(s: &Song) -> Vec<i16> {
    let step = 60.0 / s.bpm / 4.0;
    let steps = 16 * s.bars as usize;
    let per_step = (step * RATE as f32) as usize;
    let total = steps * per_step;
    let mut out = vec![0f32; total];
    let mut noise = Noise(0x1234_5678);
    for bar in 0..s.bars as usize {
        // The bass walks up a fourth every bar, so the loop moves.
        let shift = [0, 5, 3, 7][bar % 4];
        for st in 0..16usize {
            let start = (bar * 16 + st) * per_step;
            let i = st % s.bass.len();
            if s.bass[i] >= 0 {
                let f = note(s.root, s.bass[i] + shift);
                for k in 0..per_step {
                    let t = k as f32 / per_step as f32;
                    let ph = f * (start + k) as f32 / RATE as f32;
                    let env = (1.0 - t).powf(1.6);
                    out[start + k] += sample(Osc::Saw, ph) * 0.20 * env;
                }
            }
            let a = s.arp[(st + bar * 3) % s.arp.len()];
            if a >= 0 {
                let f = note(s.root * 2.0, a + shift);
                for k in 0..per_step {
                    let t = k as f32 / per_step as f32;
                    let ph = f * (start + k) as f32 / RATE as f32;
                    let env = (1.0 - t).powf(2.4);
                    out[start + k] += sample(Osc::Square, ph) * 0.07 * env;
                }
            }
            for (at, semi, len) in s.lead {
                if *at as usize == st {
                    let f = note(s.root * 2.0, *semi + shift);
                    let n = per_step * *len as usize;
                    for k in 0..n {
                        if start + k >= total {
                            break;
                        }
                        let t = k as f32 / n as f32;
                        let ph = f * k as f32 / RATE as f32;
                        let env = (1.0 - t).powf(1.2) * (1.0 + 0.15 * (t * 30.0).sin());
                        out[start + k] += sample(Osc::Bell, ph) * 0.13 * env;
                    }
                }
            }
            if s.kick.contains(&(st as u32)) {
                for k in 0..per_step.min(1800) {
                    let t = k as f32 / 1800.0;
                    let f = 120.0 * (1.0 - t).powf(3.0) + 42.0;
                    let ph = f * k as f32 / RATE as f32;
                    out[start + k] += (ph * std::f32::consts::TAU).sin() * 0.42 * (1.0 - t).powf(1.5);
                }
            }
            if s.snare.contains(&(st as u32)) {
                for k in 0..per_step.min(1500) {
                    let t = k as f32 / 1500.0;
                    out[start + k] += noise.next() * 0.22 * (1.0 - t).powf(2.0);
                }
            }
            if s.hat.contains(&(st as u32)) {
                for k in 0..per_step.min(500) {
                    let t = k as f32 / 500.0;
                    out[start + k] += noise.next() * 0.07 * (1.0 - t).powf(3.0);
                }
            }
        }
    }
    out.into_iter().map(|v| (v.clamp(-1.0, 1.0) * 30000.0) as i16).collect()
}

/// The audio device and every sound it can play.
pub struct Audio {
    sounds: Vec<Option<Sound>>,
    music: Option<Sound>,
    pub music_volume: f32,
    pub sfx_volume: f32,
    current: Option<Track>,
    /// The last time each sound played, so a burst does not stack up.
    last: Vec<f32>,
    clock: f32,
    pub ready: bool,
}

impl Audio {
    /// An audio object that plays nothing, for screenshots and for a
    /// machine whose sound device should not be opened.
    pub fn silent() -> Audio {
        Audio {
            sounds: Vec::new(),
            music: None,
            music_volume: 0.7,
            sfx_volume: 0.8,
            current: None,
            last: Vec::new(),
            clock: 0.0,
            ready: false,
        }
    }

    /// Opens the audio device and builds every sound. Returns a silent
    /// audio object when the device cannot be opened, so the game still
    /// runs on a machine without sound.
    pub fn new() -> Audio {
        let mut audio = Audio {
            sounds: vec![None; SFX_COUNT],
            music: None,
            music_volume: 0.7,
            sfx_volume: 0.8,
            current: None,
            last: vec![-1.0; SFX_COUNT],
            clock: 0.0,
            ready: false,
        };
        audio.ready = unsafe {
            ffi::InitAudioDevice();
            ffi::IsAudioDeviceReady()
        };
        if !audio.ready {
            return audio;
        }
        let all = [
            Sfx::UiMove,
            Sfx::UiOk,
            Sfx::UiBack,
            Sfx::UiError,
            Sfx::Launch,
            Sfx::Gun(Gun::Twin),
            Sfx::Gun(Gun::Spread),
            Sfx::Gun(Gun::Cannon),
            Sfx::Gun(Gun::Beam),
            Sfx::Gun(Gun::Seeker),
            Sfx::Gun(Gun::Pierce),
            Sfx::Gun(Gun::Burst),
            Sfx::Gun(Gun::Ring),
            Sfx::Gun(Gun::Needle),
            Sfx::Gun(Gun::Arc),
            Sfx::SideWingman,
            Sfx::SideMine,
            Sfx::SideMissile,
            Sfx::SideDrone,
            Sfx::SidePulse,
            Sfx::Pattern(Pattern::Aimed),
            Sfx::Pattern(Pattern::Fan),
            Sfx::Pattern(Pattern::Ring),
            Sfx::Pattern(Pattern::Spiral),
            Sfx::Pattern(Pattern::Column),
            Sfx::Pattern(Pattern::Curve),
            Sfx::Pattern(Pattern::Lance),
            Sfx::Pattern(Pattern::Orb),
            Sfx::Hit,
            Sfx::Crit,
            Sfx::Kill(Enemy::Drone),
            Sfx::Kill(Enemy::Weaver),
            Sfx::Kill(Enemy::Turret),
            Sfx::Kill(Enemy::Charger),
            Sfx::Kill(Enemy::Spinner),
            Sfx::Kill(Enemy::Brute),
            Sfx::Kill(Enemy::Warden),
            Sfx::Kill(Enemy::Splitter),
            Sfx::Kill(Enemy::Lancer),
            Sfx::Kill(Enemy::Bomber),
            Sfx::Kill(Enemy::Hunter),
            Sfx::Kill(Enemy::Wisp),
            Sfx::BossPhase,
            Sfx::BossDown,
            Sfx::ShieldHit,
            Sfx::ShieldBreak,
            Sfx::HullHit,
            Sfx::Down,
            Sfx::Revived,
            Sfx::Bomb,
            Sfx::Shard,
            Sfx::Module(Rarity::Common),
            Sfx::Module(Rarity::Rare),
            Sfx::Module(Rarity::Epic),
            Sfx::Module(Rarity::Legend),
            Sfx::Graze,
            Sfx::Combo,
            Sfx::WaveIn,
            Sfx::StageClear,
            Sfx::Warning,
            Sfx::TimeUp,
            Sfx::ComboLost,
            Sfx::Upgrade,
            Sfx::RiftEnter,
        ];
        for s in all {
            let samples = pcm(recipe(s));
            let index = s.index();
            audio.sounds[index] = Some(sound_from(&samples));
        }
        audio
    }

    /// Plays a one-shot sound. Sounds of the same kind are not replayed
    /// within 40 ms, so a burst of events does not turn into a wall of
    /// noise.
    pub fn play(&mut self, s: Sfx) {
        if !self.ready || self.sfx_volume <= 0.0 {
            return;
        }
        let i = s.index();
        if self.clock - self.last[i] < 0.04 {
            return;
        }
        self.last[i] = self.clock;
        if let Some(sound) = self.sounds.get(i).copied().flatten() {
            unsafe {
                ffi::SetSoundVolume(sound, self.sfx_volume);
                ffi::PlaySound(sound);
            }
        }
    }

    /// Starts a music track, or does nothing when it is already playing.
    pub fn music(&mut self, track: Track) {
        if !self.ready || self.current == Some(track) {
            return;
        }
        self.current = Some(track);
        if let Some(old) = self.music.take() {
            unsafe {
                ffi::StopSound(old);
                ffi::UnloadSound(old);
            }
        }
        let samples = render_song(&song(track));
        let sound = sound_from(&samples);
        self.music = Some(sound);
        unsafe {
            ffi::SetSoundVolume(sound, self.music_volume);
            ffi::PlaySound(sound);
        }
    }

    pub fn stop_music(&mut self) {
        if let Some(sound) = self.music.take() {
            unsafe {
                ffi::StopSound(sound);
                ffi::UnloadSound(sound);
            }
        }
        self.current = None;
    }

    /// Restarts the loop when it has run out and keeps the volumes current.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        if !self.ready {
            return;
        }
        if let Some(sound) = self.music {
            unsafe {
                ffi::SetSoundVolume(sound, self.music_volume);
                if !ffi::IsSoundPlaying(sound) && self.music_volume > 0.0 {
                    ffi::PlaySound(sound);
                }
            }
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        if !self.ready {
            return;
        }
        self.stop_music();
        for s in self.sounds.drain(..).flatten() {
            unsafe { ffi::UnloadSound(s) };
        }
        unsafe { ffi::CloseAudioDevice() };
    }
}

/// The colour a rarity's sound and glow share, for the presentation layer.
pub fn rarity_color(r: Rarity) -> Color {
    rgb(r.color())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Sfx; 68] = [
        Sfx::UiMove,
        Sfx::UiOk,
        Sfx::UiBack,
        Sfx::UiError,
        Sfx::Launch,
        Sfx::Gun(Gun::Twin),
        Sfx::Gun(Gun::Spread),
        Sfx::Gun(Gun::Cannon),
        Sfx::Gun(Gun::Beam),
        Sfx::Gun(Gun::Seeker),
        Sfx::Gun(Gun::Pierce),
        Sfx::Gun(Gun::Burst),
        Sfx::Gun(Gun::Ring),
        Sfx::Gun(Gun::Needle),
        Sfx::Gun(Gun::Arc),
        Sfx::SideWingman,
        Sfx::SideMine,
        Sfx::SideMissile,
        Sfx::SideDrone,
        Sfx::SidePulse,
        Sfx::Pattern(Pattern::Aimed),
        Sfx::Pattern(Pattern::Fan),
        Sfx::Pattern(Pattern::Ring),
        Sfx::Pattern(Pattern::Spiral),
        Sfx::Pattern(Pattern::Column),
        Sfx::Pattern(Pattern::Curve),
        Sfx::Pattern(Pattern::Lance),
        Sfx::Pattern(Pattern::Orb),
        Sfx::Hit,
        Sfx::Crit,
        Sfx::Kill(Enemy::Drone),
        Sfx::Kill(Enemy::Weaver),
        Sfx::Kill(Enemy::Turret),
        Sfx::Kill(Enemy::Charger),
        Sfx::Kill(Enemy::Spinner),
        Sfx::Kill(Enemy::Brute),
        Sfx::Kill(Enemy::Warden),
        Sfx::Kill(Enemy::Splitter),
        Sfx::Kill(Enemy::Lancer),
        Sfx::Kill(Enemy::Bomber),
        Sfx::Kill(Enemy::Hunter),
        Sfx::Kill(Enemy::Wisp),
        Sfx::Kill(Enemy::Prism),
        Sfx::Kill(Enemy::Crawler),
        Sfx::Kill(Enemy::Gyre),
        Sfx::Kill(Enemy::Falcon),
        Sfx::BossPhase,
        Sfx::BossDown,
        Sfx::ShieldHit,
        Sfx::ShieldBreak,
        Sfx::HullHit,
        Sfx::Down,
        Sfx::Revived,
        Sfx::Bomb,
        Sfx::Shard,
        Sfx::Module(Rarity::Common),
        Sfx::Module(Rarity::Rare),
        Sfx::Module(Rarity::Epic),
        Sfx::Module(Rarity::Legend),
        Sfx::Graze,
        Sfx::Combo,
        Sfx::WaveIn,
        Sfx::StageClear,
        Sfx::Warning,
        Sfx::TimeUp,
        Sfx::ComboLost,
        Sfx::Upgrade,
        Sfx::RiftEnter,
    ];

    #[test]
    fn every_sound_has_its_own_slot() {
        let mut seen = std::collections::BTreeSet::new();
        for s in ALL {
            let i = s.index();
            assert!(i < SFX_COUNT, "{s:?} points outside the table");
            assert!(seen.insert(i), "{s:?} shares a slot with another sound");
        }
        assert_eq!(seen.len(), SFX_COUNT, "every slot is used");
    }

    #[test]
    fn every_sound_renders_audible_samples() {
        for s in ALL {
            let samples = pcm(recipe(s));
            assert!(!samples.is_empty(), "{s:?} is silent");
            let peak = samples.iter().map(|v| v.abs() as i32).max().unwrap_or(0);
            assert!(peak > 1500, "{s:?} is too quiet: peak {peak}");
            assert!(peak <= 32000, "{s:?} clips: peak {peak}");
        }
    }

    #[test]
    fn every_gun_pattern_and_enemy_has_a_different_sound() {
        // Two recipes that render to identical samples would be impossible
        // to tell apart, so no two may match.
        let mut seen: Vec<Vec<i16>> = Vec::new();
        for s in ALL {
            let samples = pcm(recipe(s));
            assert!(!seen.contains(&samples), "{s:?} sounds the same as another sound");
            seen.push(samples);
        }
    }

    #[test]
    fn every_track_renders_a_loop_of_the_right_length() {
        for track in [Track::Menu, Track::Battle(0), Track::Battle(3), Track::Boss, Track::Endless] {
            let s = song(track);
            let samples = render_song(&s);
            let expected = (16 * s.bars as usize) * (60.0 / s.bpm / 4.0 * RATE as f32) as usize;
            assert_eq!(samples.len(), expected, "{track:?} length");
            let peak = samples.iter().map(|v| v.abs() as i32).max().unwrap_or(0);
            assert!(peak > 3000, "{track:?} is too quiet: {peak}");
            assert!(peak <= 30000, "{track:?} clips: {peak}");
        }
    }

    #[test]
    fn later_sectors_are_faster() {
        let mut last = 0.0;
        for sector in 0..4 {
            let bpm = song(Track::Battle(sector)).bpm;
            assert!(bpm > last, "sector {sector} should be faster");
            last = bpm;
        }
        assert!(song(Track::Boss).bpm > song(Track::Battle(3)).bpm, "a boss is faster than its sector");
    }

    #[test]
    fn notes_are_in_tune() {
        assert!((note(110.0, 0) - 110.0).abs() < 0.01);
        assert!((note(110.0, 12) - 220.0).abs() < 0.01);
        assert!((note(110.0, 7) - 164.81).abs() < 0.1);
    }

    #[test]
    fn the_noise_source_stays_in_range() {
        let mut n = Noise(1);
        for _ in 0..1000 {
            let v = n.next();
            assert!((-1.0..=1.0).contains(&v));
        }
    }
}
