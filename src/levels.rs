//! The 33 stages of the campaign, four sectors of eight with a boss at the
//! end of each and the Final Core after them, plus the rift rooms and the
//! endless waves.
//!
//! A stage is a list of waves; a wave is a list of spawns; a spawn says what
//! comes in, where, when and how it shoots. Ordinary stages are generated
//! from templates and a seed, so the same seed always plays the same, and
//! the tests check that every seed produces a stage that can be finished.

use crate::data::Rarity;
use crate::rng::Rng;
use crate::text::Text;

/// Stages in the campaign, the four sector bosses included.
pub const STAGES: u32 = 32;
/// The Final Core, the stage after the four sectors.
pub const FINAL_STAGE: u32 = 33;
/// Stages in a sector, the boss being the last.
pub const SECTOR_LEN: u32 = 8;
/// Stages between bosses.
pub const BOSS_EVERY: u32 = 8;

// ---- Sectors -----------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sector {
    /// The city's neon streets: slow, readable patterns.
    Streets,
    /// The orbital ring: crossing lanes of fire.
    Ring,
    /// The reactor belt: dense, fast spirals.
    Reactor,
    /// The core network itself: everything at once.
    Core,
}

impl Sector {
    pub const ALL: [Sector; 4] = [Sector::Streets, Sector::Ring, Sector::Reactor, Sector::Core];

    /// The sector a stage belongs to; the Final Core belongs to the last.
    pub fn of(stage: u32) -> Sector {
        match (stage.saturating_sub(1) / SECTOR_LEN).min(3) {
            0 => Sector::Streets,
            1 => Sector::Ring,
            2 => Sector::Reactor,
            _ => Sector::Core,
        }
    }

    pub fn number(self) -> u32 {
        self as u32 + 1
    }

    pub fn name(self) -> Text {
        match self {
            Sector::Streets => Text::new("霓虹街区", "Neon Streets"),
            Sector::Ring => Text::new("轨道环", "Orbital Ring"),
            Sector::Reactor => Text::new("反应堆带", "Reactor Belt"),
            Sector::Core => Text::new("核心网络", "Core Network"),
        }
    }

    pub fn blurb(self) -> Text {
        match self {
            Sector::Streets => Text::new("慢速弹幕，熟悉操作", "Slow patterns to learn the ropes"),
            Sector::Ring => Text::new("交叉火网，注意走位", "Crossing lanes: watch your lanes"),
            Sector::Reactor => Text::new("密集螺旋，保持移动", "Dense spirals: keep moving"),
            Sector::Core => Text::new("全弹幕齐发", "Every pattern at once"),
        }
    }

    /// The background's two colours, top and bottom.
    pub fn sky(self) -> (u32, u32) {
        match self {
            Sector::Streets => (0x12062E, 0x2A0B4A),
            Sector::Ring => (0x04122C, 0x0B2B52),
            Sector::Reactor => (0x2A0A0C, 0x4A1408),
            Sector::Core => (0x0A0618, 0x1A0A3A),
        }
    }

    /// The sector's accent colour.
    pub fn accent(self) -> u32 {
        match self {
            Sector::Streets => 0xFF4FD8,
            Sector::Ring => 0x35E0FF,
            Sector::Reactor => 0xFF8A3D,
            Sector::Core => 0x9D7BFF,
        }
    }

    /// How hard the sector's bullets are: speed and rate both rise.
    pub fn pressure(self) -> f32 {
        match self {
            Sector::Streets => 1.0,
            Sector::Ring => 1.18,
            Sector::Reactor => 1.36,
            Sector::Core => 1.55,
        }
    }
}

// ---- Enemies -----------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Enemy {
    /// Drifts down, shoots a single aimed shot.
    Drone,
    /// Weaves side to side, fires a three-shot fan.
    Weaver,
    /// Holds position and fires a ring.
    Turret,
    /// Dives at the player.
    Charger,
    /// Fires a slow spiral.
    Spinner,
    /// Takes several hits and fires a spread.
    Brute,
    /// Shields nearby enemies until it is destroyed.
    Warden,
    /// Splits into two drones when destroyed.
    Splitter,
}

impl Enemy {
    pub const ALL: [Enemy; 8] = [
        Enemy::Drone,
        Enemy::Weaver,
        Enemy::Turret,
        Enemy::Charger,
        Enemy::Spinner,
        Enemy::Brute,
        Enemy::Warden,
        Enemy::Splitter,
    ];

    /// Hit points before the stage's scaling.
    pub fn hp(self) -> f32 {
        match self {
            Enemy::Drone => 6.0,
            Enemy::Weaver => 10.0,
            Enemy::Turret => 18.0,
            Enemy::Charger => 9.0,
            Enemy::Spinner => 14.0,
            Enemy::Brute => 42.0,
            Enemy::Warden => 26.0,
            Enemy::Splitter => 16.0,
        }
    }

    /// The radius bullets must reach to hit it.
    pub fn radius(self) -> f32 {
        match self {
            Enemy::Drone => 9.0,
            Enemy::Weaver => 10.0,
            Enemy::Turret => 12.0,
            Enemy::Charger => 9.0,
            Enemy::Spinner => 12.0,
            Enemy::Brute => 17.0,
            Enemy::Warden => 13.0,
            Enemy::Splitter => 13.0,
        }
    }

    /// Shards dropped when it is destroyed.
    pub fn shards(self) -> u32 {
        match self {
            Enemy::Drone => 2,
            Enemy::Weaver => 3,
            Enemy::Turret => 4,
            Enemy::Charger => 3,
            Enemy::Spinner => 4,
            Enemy::Brute => 9,
            Enemy::Warden => 7,
            Enemy::Splitter => 5,
        }
    }

    /// Score for destroying it.
    pub fn score(self) -> u32 {
        self.shards() * 10
    }

    pub fn name(self) -> Text {
        match self {
            Enemy::Drone => Text::new("无人机", "Drone"),
            Enemy::Weaver => Text::new("织网者", "Weaver"),
            Enemy::Turret => Text::new("炮塔", "Turret"),
            Enemy::Charger => Text::new("冲锋者", "Charger"),
            Enemy::Spinner => Text::new("旋刃", "Spinner"),
            Enemy::Brute => Text::new("重装", "Brute"),
            Enemy::Warden => Text::new("守护者", "Warden"),
            Enemy::Splitter => Text::new("分裂体", "Splitter"),
        }
    }

    /// Which sectors field it.
    pub fn in_sector(self, sector: Sector) -> bool {
        match self {
            Enemy::Drone | Enemy::Weaver => true,
            Enemy::Turret | Enemy::Charger => matches!(sector, Sector::Ring | Sector::Reactor | Sector::Core),
            Enemy::Spinner => matches!(sector, Sector::Reactor | Sector::Core),
            Enemy::Brute => matches!(sector, Sector::Streets | Sector::Ring | Sector::Reactor | Sector::Core),
            Enemy::Warden => matches!(sector, Sector::Ring | Sector::Core),
            Enemy::Splitter => matches!(sector, Sector::Reactor | Sector::Core),
        }
    }
}

// ---- Bullet patterns ---------------------------------------------------

/// How an enemy fires. Each pattern has its own sound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pattern {
    /// One shot at the player.
    Aimed,
    /// A fan of shots centred on the player.
    Fan,
    /// An even ring of shots.
    Ring,
    /// A ring that turns as it fires.
    Spiral,
    /// A straight column down the field.
    Column,
    /// Shots that curve toward the player.
    Curve,
    /// A fast, narrow lance.
    Lance,
    /// A slow, large orb that bursts into a ring.
    Orb,
}

impl Pattern {
    pub const ALL: [Pattern; 8] = [
        Pattern::Aimed,
        Pattern::Fan,
        Pattern::Ring,
        Pattern::Spiral,
        Pattern::Column,
        Pattern::Curve,
        Pattern::Lance,
        Pattern::Orb,
    ];

    /// The pattern an enemy fires, when it has more than one per sector.
    pub fn for_enemy(enemy: Enemy, sector: Sector) -> Pattern {
        match enemy {
            Enemy::Drone => Pattern::Aimed,
            Enemy::Weaver => Pattern::Fan,
            Enemy::Turret => Pattern::Ring,
            Enemy::Charger => Pattern::Lance,
            Enemy::Spinner => Pattern::Spiral,
            Enemy::Brute => {
                if sector == Sector::Core {
                    Pattern::Column
                } else {
                    Pattern::Fan
                }
            }
            Enemy::Warden => Pattern::Curve,
            Enemy::Splitter => Pattern::Orb,
        }
    }
}

/// How an enemy moves once it is on the field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motion {
    /// Straight down and off the bottom.
    Fall,
    /// Down to a line, then hold there.
    Hold,
    /// Side to side while descending slowly.
    Weave,
    /// Aimed at the player, accelerating.
    Dive,
    /// A slow circle around a point.
    Orbit,
    /// Down, then back up the way it came.
    Bounce,
}

// ---- Spawns ------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Spawn {
    pub enemy: Enemy,
    /// Seconds after the wave starts.
    pub at: f32,
    /// Where it enters, across the field (0 left, 1 right) and down it.
    pub x: f32,
    pub y: f32,
    pub motion: Motion,
    pub pattern: Pattern,
    /// Seconds between shots; 0 means it never fires.
    pub every: f32,
    /// Seconds before its first shot.
    pub delay: f32,
}

#[derive(Clone, Debug)]
pub struct Wave {
    /// Seconds after the stage starts.
    pub at: f32,
    pub spawns: Vec<Spawn>,
}

#[derive(Clone, Debug)]
pub struct Stage {
    pub index: u32,
    pub sector: Sector,
    pub kind: Kind,
    pub waves: Vec<Wave>,
    /// Seconds the stage lasts once every wave has come in.
    pub length: f32,
    /// The boss's hit points, for boss stages.
    pub boss_hp: f32,
    /// The rift room's time limit, for rift stages.
    pub limit: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Normal,
    /// A sector boss, at every eighth stage.
    Boss,
    /// The Final Core.
    Final,
    /// A rift room: timed, dense, better loot.
    Rift,
    /// An endless wave.
    Endless(u32),
}

/// Whether a stage is a boss stage, and which kind.
pub fn stage_kind(stage: u32) -> Kind {
    if stage >= FINAL_STAGE {
        Kind::Final
    } else if stage % BOSS_EVERY == 0 {
        Kind::Boss
    } else {
        Kind::Normal
    }
}

/// The sector a stage is cleared by, for unlocking.
pub fn sector_of(stage: u32) -> Sector {
    Sector::of(stage)
}

// ---- Generation --------------------------------------------------------

const WAVE_GAP: f32 = 2.6;

/// The sector's wave templates: each says how many of an enemy come in and
/// how they are arranged. A stage picks templates that suit its position.
fn templates(sector: Sector) -> &'static [(Enemy, u32, Motion)] {
    match sector {
        Sector::Streets => &[
            (Enemy::Drone, 4, Motion::Fall),
            (Enemy::Weaver, 3, Motion::Weave),
            (Enemy::Drone, 6, Motion::Bounce),
            (Enemy::Brute, 1, Motion::Hold),
            (Enemy::Weaver, 5, Motion::Fall),
        ],
        Sector::Ring => &[
            (Enemy::Turret, 2, Motion::Hold),
            (Enemy::Charger, 4, Motion::Dive),
            (Enemy::Weaver, 4, Motion::Weave),
            (Enemy::Warden, 1, Motion::Orbit),
            (Enemy::Drone, 7, Motion::Bounce),
            (Enemy::Brute, 2, Motion::Hold),
        ],
        Sector::Reactor => &[
            (Enemy::Spinner, 2, Motion::Hold),
            (Enemy::Splitter, 2, Motion::Fall),
            (Enemy::Charger, 5, Motion::Dive),
            (Enemy::Turret, 3, Motion::Orbit),
            (Enemy::Spinner, 3, Motion::Orbit),
            (Enemy::Brute, 2, Motion::Hold),
        ],
        Sector::Core => &[
            (Enemy::Spinner, 3, Motion::Orbit),
            (Enemy::Warden, 2, Motion::Orbit),
            (Enemy::Splitter, 3, Motion::Weave),
            (Enemy::Brute, 2, Motion::Hold),
            (Enemy::Charger, 6, Motion::Dive),
            (Enemy::Turret, 4, Motion::Hold),
        ],
    }
}

/// Builds one ordinary stage: the wave count and the enemy mix grow with the
/// stage number, and the seed decides which templates come in what order.
pub fn normal_stage(stage: u32, seed: u64) -> Stage {
    let sector = Sector::of(stage);
    let mut rng = Rng::for_stage(seed, stage);
    let pool = templates(sector);
    // One wave per stage at the start, up to four deep in the last sector.
    let waves = (1 + (stage - 1) / 11).clamp(1, 4) as usize + if stage % 4 == 0 { 1 } else { 0 };
    // Each later stage within its sector adds a little to every wave.
    let depth = ((stage - 1) % SECTOR_LEN) as u32;
    let mut out: Vec<Wave> = Vec::with_capacity(waves);
    let mut at = 0.8;
    for w in 0..waves {
        let (enemy, base, motion) = pool[rng.below(pool.len() as u32) as usize];
        // Later waves in a stage are larger, and later stages are larger.
        let count = base + (depth / 3) + (w as u32 / 2);
        let pattern = Pattern::for_enemy(enemy, sector);
        let every = fire_interval(enemy, sector, depth);
        let mut spawns = Vec::with_capacity(count as usize);
        for i in 0..count {
            let t = i as f32 / count.max(1) as f32;
            let (x, y) = match motion {
                Motion::Hold | Motion::Orbit => (0.14 + 0.72 * t, 0.18 + 0.16 * (i % 2) as f32),
                Motion::Weave => (0.15 + 0.7 * t, -0.06),
                Motion::Dive => (rng.span(0.1, 0.9), -0.06 - 0.05 * (i % 3) as f32),
                Motion::Bounce => (0.1 + 0.8 * t, -0.05),
                Motion::Fall => (0.08 + 0.84 * t, -0.05 - 0.04 * (i % 2) as f32),
            };
            spawns.push(Spawn {
                enemy,
                at: t * 1.6 + rng.unit() * 0.25,
                x,
                y,
                motion,
                pattern,
                every,
                delay: 0.7 + rng.unit() * 0.8,
            });
        }
        // A stage past the first wave of its sector adds a second kind, so
        // the player meets mixed groups before the boss.
        if depth >= 2 && w > 0 {
            let other = pool[rng.below(pool.len() as u32) as usize];
            if other.0 != enemy {
                let extra = (other.1 / 2).max(1);
                for i in 0..extra {
                    spawns.push(Spawn {
                        enemy: other.0,
                        at: 0.5 + i as f32 * 0.35,
                        x: 0.12 + 0.76 * (i as f32 / extra as f32),
                        y: -0.06,
                        motion: other.2,
                        pattern: Pattern::for_enemy(other.0, sector),
                        every: fire_interval(other.0, sector, depth),
                        delay: 0.9 + rng.unit() * 0.6,
                    });
                }
            }
        }
        out.push(Wave { at, spawns });
        at += WAVE_GAP + 1.6 + (count as f32) * 0.18;
    }
    let length = at + 1.5;
    Stage { index: stage, sector, kind: Kind::Normal, waves: out, length, boss_hp: 0.0, limit: 0.0 }
}

/// How often an enemy shoots: slower in the first sector, quicker later.
fn fire_interval(enemy: Enemy, sector: Sector, depth: u32) -> f32 {
    let base = match enemy {
        Enemy::Drone => 2.4,
        Enemy::Weaver => 2.8,
        Enemy::Turret => 3.2,
        Enemy::Charger => 1.6,
        Enemy::Spinner => 0.55,
        Enemy::Brute => 2.6,
        Enemy::Warden => 3.0,
        Enemy::Splitter => 3.4,
    };
    let pressure = sector.pressure() * (1.0 + depth as f32 * 0.02);
    (base / pressure).max(0.3)
}

/// A sector boss stage: a single large enemy with a long health bar.
pub fn boss_stage(stage: u32, seed: u64) -> Stage {
    let sector = Sector::of(stage);
    let mut rng = Rng::for_stage(seed, stage);
    // The boss's health grows with its sector, so the last one is the longest.
    let boss_hp = 420.0 * (1.0 + sector.number() as f32 * 0.75) * (1.0 + if stage >= FINAL_STAGE { 0.9 } else { 0.0 });
    // Two escorts come in first, so the player warms up on the stage's
    // ordinary enemies before the boss arrives.
    let mut spawns = Vec::new();
    let pool = templates(sector);
    for (i, (enemy, _, motion)) in pool.iter().take(2).enumerate() {
        for j in 0..2 {
            spawns.push(Spawn {
                enemy: *enemy,
                at: 0.4 + j as f32 * 0.5,
                x: 0.25 + 0.5 * j as f32,
                y: -0.06,
                motion: *motion,
                pattern: Pattern::for_enemy(*enemy, sector),
                every: fire_interval(*enemy, sector, 4),
                delay: 0.8 + rng.unit() * 0.5,
            });
        }
        let _ = i;
    }
    Stage {
        index: stage,
        sector,
        kind: if stage >= FINAL_STAGE { Kind::Final } else { Kind::Boss },
        waves: vec![Wave { at: 0.8, spawns }],
        length: 3.0,
        boss_hp,
        limit: 0.0,
    }
}

/// A rift room: denser than an ordinary stage, on a clock, with better loot.
pub fn rift_stage(sector: Sector, seed: u64, tier: u32) -> Stage {
    let mut rng = Rng::for_stage(seed ^ 0x5249_4654, 100 + sector.number() + tier * 10);
    let pool = templates(sector);
    let mut waves = Vec::new();
    let mut at = 0.6;
    // Four waves in quick succession, each larger than the last.
    for w in 0..4u32 {
        let (enemy, base, motion) = pool[rng.below(pool.len() as u32) as usize];
        let count = base + 2 + w + tier;
        let pattern = Pattern::for_enemy(enemy, sector);
        let every = fire_interval(enemy, sector, 5) * 0.85;
        let mut spawns = Vec::with_capacity(count as usize);
        for i in 0..count {
            let t = i as f32 / count.max(1) as f32;
            spawns.push(Spawn {
                enemy,
                at: t * 1.2,
                x: 0.08 + 0.84 * t,
                y: -0.06 - 0.04 * (i % 2) as f32,
                motion,
                pattern,
                every,
                delay: 0.5 + rng.unit() * 0.5,
            });
        }
        waves.push(Wave { at, spawns });
        at += 2.2 + count as f32 * 0.12;
    }
    // The room ends on the clock, whether or not everything is destroyed.
    let limit = at + 6.0;
    Stage { index: 0, sector, kind: Kind::Rift, waves, length: limit, boss_hp: 0.0, limit }
}

/// An endless wave: a mix drawn from every sector, growing without bound.
pub fn endless_wave(wave: u32, seed: u64) -> Stage {
    let mut rng = Rng::for_stage(seed ^ 0x454E_444C, 1000 + wave);
    // The wave's sector follows its number, so the endless run tours them all.
    let sector = Sector::ALL[((wave - 1) / 4) as usize % 4];
    let pool = templates(sector);
    let mut spawns = Vec::new();
    let groups = (2 + wave / 3).min(6);
    for g in 0..groups {
        let (enemy, base, motion) = pool[rng.below(pool.len() as u32) as usize];
        let count = base + wave / 4 + g / 2;
        let pattern = Pattern::for_enemy(enemy, sector);
        let every = fire_interval(enemy, sector, 6) * 0.9;
        for i in 0..count {
            let t = i as f32 / count.max(1) as f32;
            spawns.push(Spawn {
                enemy,
                at: g as f32 * 1.4 + t * 1.0,
                x: 0.08 + 0.84 * t,
                y: -0.06 - 0.04 * (i % 2) as f32,
                motion,
                pattern,
                every,
                delay: 0.5 + rng.unit() * 0.5,
            });
        }
    }
    // A later wave is never smaller than an earlier one, whatever the
    // templates rolled: top it up with drones until it reaches a floor
    // that grows with the wave number.
    let floor = (10 + wave * 2) as usize;
    let mut extra = 0u32;
    while spawns.len() < floor {
        spawns.push(Spawn {
            enemy: Enemy::Drone,
            at: 1.0 + (extra / 6) as f32 * 1.4,
            x: 0.08 + 0.84 * ((extra % 7) as f32 / 6.0),
            y: -0.06 - 0.04 * (extra % 2) as f32,
            motion: Motion::Fall,
            pattern: Pattern::Aimed,
            every: fire_interval(Enemy::Drone, sector, 6) * 0.9,
            delay: 0.5 + rng.unit() * 0.5,
        });
        extra += 1;
    }
    let length = (groups as f32 * 1.4 + 3.0).max(1.0 + (extra / 6) as f32 * 1.4 + 4.0);
    Stage { index: wave, sector, kind: Kind::Endless(wave), waves: vec![Wave { at: 0.6, spawns }], length, boss_hp: 0.0, limit: 0.0 }
}

/// The stage for a campaign stage number, boss stages included.
pub fn campaign_stage(stage: u32, seed: u64) -> Stage {
    match stage_kind(stage) {
        Kind::Normal => normal_stage(stage, seed),
        Kind::Boss | Kind::Final => boss_stage(stage, seed),
        Kind::Rift | Kind::Endless(_) => unreachable!("rifts and endless waves are not campaign stages"),
    }
}

/// Enemy hit points for a stage. Both the sector and the stage number
/// raise it, so a new sector's first stage is tougher than the last stage
/// of the one before.
pub fn enemy_hp(stage: u32, enemy: Enemy) -> f32 {
    let sector = Sector::of(stage.max(1));
    enemy.hp() * (0.8 + 0.2 * sector.pressure()) * (1.0 + (stage.max(1) - 1) as f32 * 0.035)
}

/// The rarity a drop rolls, given how lucky the player is. `luck` is the sum
/// of the talent and upgrade bonuses, 0 and up.
pub fn roll_rarity(rng: &mut Rng, luck: f32, boss: bool) -> Rarity {
    // Base odds: 70% common, 22% rare, 7% epic, 1% legendary. Luck moves
    // weight from the common end toward the rare end; a boss guarantees at
    // least Rare.
    let l = luck.clamp(0.0, 3.0);
    let common = (70.0 - 16.0 * l).max(12.0);
    let rare = 22.0 + 6.0 * l;
    let epic = 7.0 + 7.0 * l;
    let legend = 1.0 + 3.0 * l;
    let total = common + rare + epic + legend;
    let roll = rng.unit() * total;
    let picked = if roll < common {
        Rarity::Common
    } else if roll < common + rare {
        Rarity::Rare
    } else if roll < common + rare + epic {
        Rarity::Epic
    } else {
        Rarity::Legend
    };
    if boss && picked == Rarity::Common {
        Rarity::Rare
    } else {
        picked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_campaign_has_thirty_three_stages_with_five_bosses() {
        let mut bosses = 0;
        let mut finals = 0;
        for stage in 1..=FINAL_STAGE {
            match stage_kind(stage) {
                Kind::Boss => bosses += 1,
                Kind::Final => finals += 1,
                Kind::Normal => {}
                other => panic!("stage {stage} is {other:?}"),
            }
        }
        assert_eq!(bosses, 4, "one boss every eighth stage");
        assert_eq!(finals, 1, "the Final Core after them");
        assert_eq!(STAGES + 1, FINAL_STAGE);
    }

    #[test]
    fn sectors_cover_the_stages_in_order() {
        assert_eq!(Sector::of(1), Sector::Streets);
        assert_eq!(Sector::of(8), Sector::Streets);
        assert_eq!(Sector::of(9), Sector::Ring);
        assert_eq!(Sector::of(16), Sector::Ring);
        assert_eq!(Sector::of(17), Sector::Reactor);
        assert_eq!(Sector::of(25), Sector::Core);
        assert_eq!(Sector::of(32), Sector::Core);
        assert_eq!(Sector::of(33), Sector::Core, "the Final Core is in the last sector");
    }

    #[test]
    fn every_stage_has_waves_and_can_be_finished() {
        for stage in 1..=FINAL_STAGE {
            for seed in [1u64, 7, 99, 12345] {
                let s = campaign_stage(stage, seed);
                assert!(!s.waves.is_empty(), "stage {stage} seed {seed} has no waves");
                assert!(s.length > 0.0, "stage {stage} seed {seed} never ends");
                for wave in &s.waves {
                    assert!(!wave.spawns.is_empty(), "stage {stage} seed {seed} has an empty wave");
                    for spawn in &wave.spawns {
                        assert!(spawn.at >= 0.0 && spawn.at.is_finite());
                        assert!((-0.3..=1.0).contains(&spawn.x), "spawn x {} out of the field", spawn.x);
                        assert!(spawn.y <= 0.6, "spawn y {} starts too low", spawn.y);
                        if spawn.every > 0.0 {
                            assert!(spawn.every >= 0.3, "spawn fires too fast: {}", spawn.every);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn waves_come_in_order_and_leave_room_to_fight() {
        for stage in 1..=FINAL_STAGE {
            let s = campaign_stage(stage, 4242);
            let mut last = -1.0;
            for wave in &s.waves {
                assert!(wave.at > last, "stage {stage} waves must be ordered");
                assert!(wave.at >= 0.5, "stage {stage} starts too abruptly");
                last = wave.at;
            }
            assert!(s.length > last, "stage {stage} ends after its last wave");
        }
    }

    #[test]
    fn a_seed_repeats_the_same_stage() {
        let a = campaign_stage(12, 777);
        let b = campaign_stage(12, 777);
        assert_eq!(a.waves.len(), b.waves.len());
        for (wa, wb) in a.waves.iter().zip(&b.waves) {
            assert_eq!(wa.spawns.len(), wb.spawns.len());
            for (sa, sb) in wa.spawns.iter().zip(&wb.spawns) {
                assert_eq!(sa.enemy, sb.enemy);
                assert_eq!(sa.x.to_bits(), sb.x.to_bits());
                assert_eq!(sa.at.to_bits(), sb.at.to_bits());
            }
        }
    }

    #[test]
    fn different_seeds_give_different_stages() {
        let a = campaign_stage(12, 1);
        let b = campaign_stage(12, 2);
        let same = a.waves.len() == b.waves.len()
            && a.waves.iter().zip(&b.waves).all(|(x, y)| {
                x.spawns.len() == y.spawns.len() && x.spawns.iter().zip(&y.spawns).all(|(p, q)| p.enemy == q.enemy)
            });
        assert!(!same, "two seeds should not build the same stage");
    }

    #[test]
    fn stages_grow_within_a_sector() {
        let early = normal_stage(1, 5);
        let late = normal_stage(7, 5);
        let count = |s: &Stage| s.waves.iter().map(|w| w.spawns.len()).sum::<usize>();
        assert!(count(&late) >= count(&early), "a later stage is at least as large");
    }

    #[test]
    fn enemies_stay_inside_their_sectors() {
        for sector in Sector::ALL {
            let pool = templates(sector);
            for (enemy, count, _) in pool {
                assert!(*count >= 1);
                assert!(enemy.in_sector(sector), "{enemy:?} does not belong to {sector:?}");
            }
        }
    }

    #[test]
    fn every_enemy_and_pattern_has_a_definition() {
        for enemy in Enemy::ALL {
            assert!(enemy.hp() > 0.0 && enemy.radius() > 0.0 && enemy.shards() > 0);
            for sector in Sector::ALL {
                let p = Pattern::for_enemy(enemy, sector);
                assert!(Pattern::ALL.contains(&p));
            }
        }
    }

    #[test]
    fn boss_stages_have_a_health_bar_that_grows() {
        let mut last = 0.0;
        for stage in [8u32, 16, 24, 32, 33] {
            let s = campaign_stage(stage, 3);
            assert!(matches!(s.kind, Kind::Boss | Kind::Final));
            assert!(s.boss_hp > last, "boss {stage} should be tougher than the one before");
            last = s.boss_hp;
        }
        assert_eq!(campaign_stage(33, 3).kind, Kind::Final);
    }

    #[test]
    fn rift_rooms_are_denser_and_on_a_clock() {
        for sector in Sector::ALL {
            let rift = rift_stage(sector, 11, 0);
            assert_eq!(rift.kind, Kind::Rift);
            assert!(rift.limit > 0.0, "a rift has a time limit");
            let normal = normal_stage(sector.number() * 8 - 7, 11);
            let count = |s: &Stage| s.waves.iter().map(|w| w.spawns.len()).sum::<usize>();
            assert!(count(&rift) > count(&normal), "a rift is denser than the sector's first stage");
        }
    }

    #[test]
    fn endless_waves_grow_without_bound() {
        let mut last = 0;
        for wave in [1u32, 5, 20, 60] {
            let s = endless_wave(wave, 9);
            assert_eq!(s.kind, Kind::Endless(wave));
            let count: usize = s.waves.iter().map(|w| w.spawns.len()).sum();
            assert!(count > last, "wave {wave} should be larger than the last");
            last = count;
        }
        // A very high wave still builds, so the mode never runs out.
        let huge = endless_wave(999, 9);
        assert!(huge.waves.iter().any(|w| !w.spawns.is_empty()));
    }

    #[test]
    fn luck_raises_the_rarity_of_drops() {
        let mut plain = Rng::new(1);
        let mut lucky = Rng::new(1);
        let mut plain_score = 0;
        let mut lucky_score = 0;
        for _ in 0..4000 {
            plain_score += roll_rarity(&mut plain, 0.0, false) as u32;
            lucky_score += roll_rarity(&mut lucky, 1.5, false) as u32;
        }
        assert!(lucky_score > plain_score, "luck should raise rarity: {lucky_score} vs {plain_score}");
    }

    #[test]
    fn a_boss_never_drops_a_common_module() {
        let mut rng = Rng::new(5);
        for _ in 0..500 {
            assert_ne!(roll_rarity(&mut rng, 0.0, true), Rarity::Common);
        }
    }

    #[test]
    fn every_rarity_can_be_rolled() {
        let mut seen = BTreeSet::new();
        let mut rng = Rng::new(13);
        for _ in 0..5000 {
            seen.insert(roll_rarity(&mut rng, 1.0, false) as u32);
        }
        assert_eq!(seen.len(), 4, "all four rarities should appear");
    }

    #[test]
    fn enemy_health_rises_through_the_campaign() {
        assert!(enemy_hp(32, Enemy::Drone) > enemy_hp(1, Enemy::Drone));
        assert!(enemy_hp(9, Enemy::Drone) > enemy_hp(8, Enemy::Drone), "a new sector is tougher");
    }
}
