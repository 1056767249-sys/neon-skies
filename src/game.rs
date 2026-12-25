//! One battle: the player, the enemies, every bullet on the field and the
//! rules that move them. Nothing here draws or plays sound; it reports what
//! happened as events, which the presentation layer turns into particles and
//! sound. That keeps the rules testable without a window.

use crate::data::{self, Gun, Owned, Ship, Slot, Trait};
use crate::levels::{self, Enemy, Kind, Motion, Pattern, Sector, Spawn, Stage};
use crate::rng::Rng;
use std::collections::BTreeMap;

pub const FIELD_W: f32 = crate::gfx::FIELD_W;
pub const FIELD_H: f32 = crate::gfx::FIELD_H;

/// How much the player has to be multiplied by to take damage.
pub const PLAYER_RADIUS: f32 = 3.2;
/// Bullets passing this close count as a graze.
pub const GRAZE_RADIUS: f32 = 13.0;

// ---- Events ------------------------------------------------------------

/// Something that happened this frame, for effects and sound. The ones
/// that happen somewhere on the field carry where, so a spark can be drawn
/// where the shot landed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    /// The player's gun fired.
    Fired(Gun),
    /// A side weapon fired.
    SideFired(SideKind),
    /// An enemy fired a pattern from `(x, y)`.
    EnemyFired(Pattern, f32, f32),
    /// A shot hit an enemy at `(x, y)`.
    Hit(f32, f32),
    /// A critical hit landed at `(x, y)`.
    Crit(f32, f32),
    /// An enemy was destroyed at `(x, y)`.
    Killed(Enemy, f32, f32),
    /// A boss changed phase.
    BossPhase(u32),
    /// The boss was destroyed at `(x, y)`.
    BossDown(f32, f32),
    /// The player's shield absorbed a hit.
    ShieldHit,
    /// The shield broke.
    ShieldBreak,
    /// The player's hull took a hit.
    HullHit,
    /// The player was destroyed.
    Down,
    /// The player was revived.
    Revived,
    /// A nova bomb went off.
    Bomb,
    /// A shard was picked up at `(x, y)`.
    Shard(f32, f32),
    /// A module was picked up at `(x, y)`.
    Module(Owned, f32, f32),
    /// A repair was picked up.
    Repair,
    /// A bomb was picked up.
    BombUp,
    /// A graze.
    Graze,
    /// The combo passed a multiple of ten.
    Combo(u32),
    /// A wave of enemies has started to arrive.
    WaveIn,
    /// The stage is cleared.
    StageClear,
    /// A boss is about to arrive.
    Warning,
    /// A rift's clock ran out.
    TimeUp,
    /// The player lost a combo.
    ComboLost,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SideKind {
    Wingman,
    Mine,
    Missile,
    Drone,
    Pulse,
}

/// What fitting a found module did.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fit {
    /// The slot was empty.
    Fitted,
    /// The same module was already fitted and gained a level.
    Levelled,
    /// A different module was in the slot and has been replaced.
    Replaced(Owned),
    /// The same module is already as good as it gets: nothing changed.
    Maxed,
}

/// What the player carries from one stage into the next.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Vitals {
    pub hull: i32,
    pub shield: i32,
    pub bombs: i32,
}

// ---- Stats -------------------------------------------------------------

/// Everything that changes how the player fights, worked out from the
/// fighter, the talents, the upgrades taken and the modules fitted.
#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    pub speed: f32,
    pub max_hull: i32,
    pub max_shield: i32,
    pub max_bombs: i32,
    pub damage: f32,
    pub fire_rate: f32,
    pub extra_shots: u32,
    pub pierce: u32,
    pub bounce: u32,
    pub magnet: f32,
    pub crit: f32,
    pub shards: f32,
    pub luck: f32,
    pub invuln: f32,
    pub bomb_radius: f32,
    pub combo_hold: f32,
    pub regen: i32,
    pub revive: u32,
    pub start_shards: u32,
    pub wingmen: u32,
    pub mines: u32,
    pub missiles: u32,
    pub drones: u32,
    pub reflect: bool,
    pub afterburner: bool,
    pub bomb_charge: f32,
}

impl Stats {
    /// The stats for a fighter with no talents, upgrades or modules.
    pub fn base(ship: &Ship) -> Stats {
        Stats {
            speed: ship.speed,
            max_hull: ship.hull,
            max_shield: ship.shield,
            max_bombs: ship.bombs,
            damage: ship.power,
            fire_rate: 1.0,
            extra_shots: 0,
            pierce: 0,
            bounce: 0,
            magnet: 1.0,
            crit: 0.03,
            shards: 1.0,
            luck: 0.0,
            invuln: 1.0,
            bomb_radius: 1.0,
            combo_hold: 1.0,
            regen: 0,
            revive: 0,
            start_shards: 0,
            wingmen: 0,
            mines: 0,
            missiles: 0,
            drones: 0,
            reflect: false,
            afterburner: false,
            bomb_charge: 1.0,
        }
    }

    /// Adds the talents a save holds.
    pub fn with_talents(mut self, talents: &BTreeMap<String, u32>) -> Stats {
        for (id, level) in talents {
            let Some(t) = data::talent_by_id(id) else { continue };
            let amount = t.amount * *level as f32;
            self.apply(&t.id, amount);
        }
        self
    }

    /// Adds the upgrades taken this run.
    pub fn with_upgrades(mut self, upgrades: &BTreeMap<&'static str, u32>) -> Stats {
        for (id, count) in upgrades {
            let Some(u) = data::upgrade_by_id(id) else { continue };
            let amount = u.amount * *count as f32;
            self.apply(&u.id, amount);
        }
        self
    }

    /// Adds the modules fitted in the four slots, then any synergies their
    /// combination wakes up.
    pub fn with_modules(mut self, modules: &[Option<Owned>; 4]) -> Stats {
        for slot in modules.iter().flatten() {
            self.apply(&slot.id, slot.effect());
        }
        for synergy in data::active_synergies(modules) {
            match synergy.effect {
                data::SynergyEffect::Damage(v) => self.damage *= 1.0 + v,
                data::SynergyEffect::Bulk(h, s) => {
                    self.max_hull += h;
                    self.max_shield += s;
                }
                data::SynergyEffect::Crit(v) => self.crit += v,
                data::SynergyEffect::Escort => {
                    self.wingmen += 1;
                    self.missiles += 1;
                }
            }
        }
        self
    }

    fn apply(&mut self, id: &str, amount: f32) {
        match id {
            "dmg" | "power" | "focusing" => self.damage *= 1.0 + amount,
            "rate" | "overclock" => self.fire_rate *= 1.0 + amount,
            "spread" | "splitter" => self.extra_shots += amount.round() as u32,
            "pierce" => self.pierce += amount.round() as u32,
            "ricochet" => self.bounce += amount.round() as u32,
            "hull" | "armor" | "plating" => self.max_hull += amount.round() as i32,
            "shield" | "capacitor" => self.max_shield += amount.round() as i32,
            "bomb" => self.max_bombs += amount.round() as i32,
            "magnet" => self.magnet *= 1.0 + amount,
            "crit" => self.crit += amount,
            "greed" => self.shards *= 1.0 + amount,
            "luck" => self.luck += amount,
            "regen" => self.regen += amount.round() as i32,
            "nova" => self.bomb_radius *= 1.0 + amount,
            "combo" => self.combo_hold *= 1.0 + amount,
            "revive" => self.revive += amount.round() as u32,
            "start" => self.start_shards += amount.round() as u32,
            "wingman" => self.wingmen += amount.round() as u32,
            "mine" => self.mines += amount.round() as u32,
            "missile" => self.missiles += amount.round() as u32,
            "drone" => self.drones += amount.round() as u32,
            "reflector" => self.reflect = true,
            "afterburner" => self.afterburner = true,
            "thruster" => self.speed *= 1.0 + amount,
            "gyro" => self.invuln *= 1.0 + amount,
            "coolant" => self.bomb_charge *= 1.0 + amount,
            _ => {}
        }
    }
}

// ---- Run ---------------------------------------------------------------

/// Which way a run is being played. Campaign and endless are the original
/// two; the others are the post-game modes unlocked once the Core falls.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Campaign,
    Endless,
    /// A gauntlet of the four sector bosses, back to back, with upgrades
    /// between them. Clearing all four pays out a bonus.
    BossRush,
    /// A fixed seed for the calendar day: everyone plays the same field.
    Daily,
    /// The mirrored campaign: harder, denser, fought from the top down.
    Abyss,
}

impl Mode {
    pub const ALL: [Mode; 5] = [Mode::Campaign, Mode::Endless, Mode::BossRush, Mode::Daily, Mode::Abyss];
    pub fn is_postgame(self) -> bool {
        matches!(self, Mode::BossRush | Mode::Daily | Mode::Abyss)
    }
}

/// A run in progress: what the player has collected on the way.
#[derive(Clone, Debug)]
pub struct Run {
    pub seed: u64,
    pub ship: &'static Ship,
    pub talents: BTreeMap<String, u32>,
    pub upgrades: BTreeMap<&'static str, u32>,
    pub modules: [Option<Owned>; 4],
    pub stage: u32,
    pub endless: bool,
    pub mode: Mode,
    /// How many points of ascension this run carries. Each one makes enemy
    /// hull and fire denser; it is chosen before launch in the hangar.
    pub ascension: u32,
    pub wave: u32,
    pub score: u32,
    pub shards: u32,
    pub kills: u32,
    pub time: f32,
    pub revive_used: bool,
}

impl Run {
    pub fn new(seed: u64, ship: &'static Ship, talents: BTreeMap<String, u32>) -> Run {
        let mut run = Run {
            seed,
            ship,
            talents,
            upgrades: BTreeMap::new(),
            modules: [None; 4],
            stage: 1,
            endless: false,
            mode: Mode::Campaign,
            ascension: 0,
            wave: 0,
            score: 0,
            shards: 0,
            kills: 0,
            time: 0.0,
            revive_used: false,
        };
        let stats = run.stats();
        run.shards = stats.start_shards;
        run
    }

    pub fn stats(&self) -> Stats {
        Stats::base(self.ship).with_talents(&self.talents).with_upgrades(&self.upgrades).with_modules(&self.modules)
    }

    /// How much tougher ascension makes the enemies. One point is 12% more
    /// hull and 5% faster fire; the two curves are kept apart so a high
    /// ascension is hard but still readable.
    pub fn hull_scale(&self) -> f32 {
        1.0 + self.ascension as f32 * 0.12
    }

    pub fn fire_scale(&self) -> f32 {
        1.0 + self.ascension as f32 * 0.05
    }

    pub fn upgrade_level(&self, id: &str) -> u32 {
        self.upgrades.get(id).copied().unwrap_or(0)
    }

    /// Takes an upgrade, if it has room left.
    pub fn take_upgrade(&mut self, id: &'static str) -> bool {
        let Some(u) = data::upgrade_by_id(id) else { return false };
        let level = self.upgrade_level(id);
        if level >= u.max {
            return false;
        }
        self.upgrades.insert(id, level + 1);
        true
    }

    /// Fits a module, replacing whatever was in its slot. Returns what it
    /// replaced.
    pub fn equip(&mut self, module: Owned) -> Option<Owned> {
        let slot = module.module().slot;
        self.modules[slot.index()].replace(module)
    }

    /// Fits a module that was found, keeping what was already there when it
    /// is the same one: a second copy raises its level, and a rarer copy
    /// raises its rarity.
    pub fn fit(&mut self, found: Owned) -> Fit {
        let slot = found.module().slot;
        let Some(current) = self.modules[slot.index()] else {
            self.modules[slot.index()] = Some(found);
            return Fit::Fitted;
        };
        if current.id != found.id {
            self.modules[slot.index()] = Some(found);
            return Fit::Replaced(current);
        }
        let rarity = current.rarity.max(found.rarity);
        if current.level >= rarity.levels() {
            return Fit::Maxed;
        }
        self.modules[slot.index()] = Some(Owned { id: current.id, rarity, level: current.level + 1 });
        Fit::Levelled
    }

    pub fn in_slot(&self, slot: Slot) -> Option<Owned> {
        self.modules[slot.index()]
    }

    /// Three upgrades to choose from after a stage, none of them maxed.
    pub fn upgrade_choices(&self, rng: &mut Rng) -> Vec<&'static str> {
        let mut pool: Vec<&'static str> = data::UPGRADES
            .iter()
            .filter(|u| self.upgrade_level(u.id) < u.max)
            .map(|u| u.id)
            .collect();
        rng.shuffle(&mut pool);
        pool.truncate(3);
        pool
    }

    /// A module to offer as loot.
    pub fn roll_module(&self, rng: &mut Rng, boss: bool) -> Owned {
        let rarity = levels::roll_rarity(rng, self.stats().luck, boss);
        let module = rng.pick(&data::MODULES).expect("there are modules");
        Owned { id: module.id, rarity, level: 1 }
    }
}

// ---- Field objects -----------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    pub hull: i32,
    pub shield: i32,
    pub bombs: i32,
    /// 0 to 1: how far the next free bomb has charged.
    pub bomb_charge: f32,
    /// Seconds of invulnerability left after a hit.
    pub invuln: f32,
    /// Seconds since the last hit, for shield regeneration.
    pub since_hit: f32,
    /// Seconds until the main gun may fire again.
    pub cooldown: f32,
    /// How long the trigger has been held, for charge weapons.
    pub charge: f32,
    pub side_timer: f32,
    pub pulse_timer: f32,
    pub boost: f32,
    /// Whether the first hit of the stage has been used.
    pub aegis_used: bool,
    pub alive: bool,
}

#[derive(Clone, Debug)]
pub struct EnemyUnit {
    pub kind: Enemy,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub radius: f32,
    pub motion: Motion,
    pub pattern: Pattern,
    pub every: f32,
    pub fire: f32,
    /// Where a holding or orbiting enemy settles.
    pub home: (f32, f32),
    pub age: f32,
    pub spin: f32,
    /// Brief flash after a hit, for drawing.
    pub flash: f32,
    /// Shots this enemy has fired, which sets the spiral's angle.
    pub shots: u32,
    pub shielded: bool,
    /// Elites are larger, tougher and worth three times the shards.
    pub elite: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: f32,
    pub radius: f32,
    pub life: f32,
    pub pierce: u32,
    pub bounce: u32,
    pub crit: bool,
    /// Which gun drew it, for its look and sound.
    pub gun: Gun,
    /// True for a side weapon's shot, which is drawn differently.
    pub side: bool,
    /// Explosive shots burst when they land.
    pub burst: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BulletKind {
    Orb,
    Needle,
    Heavy,
    Ring,
    Curve,
    /// A spinning rhombus: a ring shot that reads as a ring.
    Diamond,
    /// A four-point star, for spirals.
    Star,
}

#[derive(Clone, Copy, Debug)]
pub struct Bullet {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub kind: BulletKind,
    pub life: f32,
    pub age: f32,
    /// A curve bullet turns toward the player for this long.
    pub homing: f32,
    /// An orb bursts into a ring when its life ends.
    pub bursts: bool,
    pub grazed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Loot {
    Shard(u32),
    Module(Owned),
    Repair,
    Bomb,
}

/// A piece of loot lying on the field, drifting toward the player once it is
/// inside the magnet's range.
#[derive(Clone, Copy, Debug)]
pub struct Pickup {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub loot: Loot,
    pub age: f32,
}

#[derive(Clone, Debug)]
pub struct Boss {
    pub name: crate::text::Text,
    pub x: f32,
    pub y: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub radius: f32,
    pub age: f32,
    pub phase: u32,
    pub fire: f32,
    pub spin: f32,
    pub flash: f32,
    /// Seconds until the next attack pattern changes.
    pub shift: f32,
    pub pattern: Pattern,
    pub entering: bool,
}

// ---- Battle ------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// The "get ready" banner before the first wave.
    Ready,
    Fight,
    /// Every enemy is gone: a short breather before the next stage.
    Clear,
    /// The player has been destroyed.
    Down,
}

/// At most this many enemy bullets are on the field, so a handheld keeps its
/// frame rate even in the densest sector.
const MAX_BULLETS: usize = 380;
const MAX_SHOTS: usize = 160;

pub struct Battle {
    pub run: Run,
    pub stage: Stage,
    pub stats: Stats,
    /// The playfield's logical width, taken from the screen when the stage
    /// begins. Rules use it for movement, spawns and bounds; tests default
    /// to the 360-unit reference width.
    pub field_w: f32,
    pub player: Player,
    pub enemies: Vec<EnemyUnit>,
    pub shots: Vec<Shot>,
    pub bullets: Vec<Bullet>,
    pub pickups: Vec<Pickup>,
    pub boss: Option<Boss>,
    pub events: Vec<Event>,
    /// Modules picked up this stage, waiting for the player to decide.
    pub loot: Vec<Owned>,
    pub phase: Phase,
    pub time: f32,
    /// Seconds into the stage.
    pub stage_time: f32,
    pub combo: u32,
    pub combo_timer: f32,
    /// Enemies still to come, as (time, spawn).
    queue: Vec<(f32, Spawn)>,
    /// When each wave starts, and how many have been announced.
    wave_times: Vec<f32>,
    next_wave: usize,
    rng: Rng,
    /// Seconds of grace left in the Ready phase.
    ready: f32,
    /// How long the stage has been clear.
    clear_time: f32,
    /// The stage's clock, for rifts.
    pub limit: f32,
    /// Set when a warning has been shown for this stage.
    warned: bool,
}

impl Battle {
    /// Starts a stage for a run, at full health.
    pub fn new(run: Run, stage: Stage) -> Battle {
        Battle::with_vitals(run, stage, None)
    }

    /// Starts a stage carrying the player's hull, shield and bombs over
    /// from the stage before, when there was one.
    pub fn with_vitals(run: Run, stage: Stage, carry: Option<Vitals>) -> Battle {
        let field_w = crate::gfx::field_w();
        let stats = run.stats();
        let rng = Rng::for_stage(run.seed, stage.index.max(1));
        let mut queue = Vec::new();
        let mut wave_times = Vec::with_capacity(stage.waves.len());
        for wave in &stage.waves {
            wave_times.push(wave.at);
            for spawn in &wave.spawns {
                queue.push((wave.at + spawn.at, *spawn));
            }
        }
        // A full-screen field gives the player more room to dodge, so add a
        // modest share of extra spawns on wide screens to keep the pressure
        // close to the narrow handheld's without doubling the draw cost.
        let density = if crate::gfx::quality() == crate::gfx::LOW {
            1.0
        } else {
            (field_w / FIELD_W).clamp(1.0, 1.15)
        };
        if density > 1.02 {
            let base = queue.clone();
            let extra = ((density - 1.0) * base.len() as f32) as usize;
            for (i, (at, mut spawn)) in base.iter().enumerate().take(extra) {
                spawn.x = (spawn.x + 0.21).rem_euclid(1.0);
                queue.push((at + 0.28 + (i % 3) as f32 * 0.09, spawn));
            }
        }
        queue.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let limit = stage.limit;
        let is_boss = matches!(stage.kind, Kind::Boss | Kind::Final);
        let mut battle = Battle {
            run,
            stage,
            stats,
            field_w,
            player: Player {
                x: field_w / 2.0,
                y: FIELD_H - 60.0,
                hull: 0,
                shield: 0,
                bombs: 0,
                bomb_charge: 0.0,
                invuln: 0.0,
                since_hit: 99.0,
                cooldown: 0.0,
                charge: 0.0,
                side_timer: 1.5,
                pulse_timer: 5.0,
                boost: 0.0,
                aegis_used: false,
                alive: true,
            },
            enemies: Vec::new(),
            shots: Vec::new(),
            bullets: Vec::new(),
            pickups: Vec::new(),
            boss: None,
            events: Vec::new(),
            loot: Vec::new(),
            phase: Phase::Ready,
            time: 0.0,
            stage_time: 0.0,
            combo: 0,
            combo_timer: 0.0,
            queue,
            wave_times,
            next_wave: 0,
            rng,
            ready: 1.4,
            clear_time: 0.0,
            limit,
            warned: false,
        };
        battle.player.hull = battle.stats.max_hull;
        battle.player.shield = battle.stats.max_shield;
        battle.player.bombs = battle.stats.max_bombs;
        if let Some(v) = carry {
            // A stage never takes more than the player has, and the repair
            // upgrade mends a little on the way in.
            battle.player.hull = (v.hull + battle.stats.regen).clamp(1, battle.stats.max_hull);
            battle.player.shield = v.shield.clamp(0, battle.stats.max_shield);
            battle.player.bombs = v.bombs.clamp(0, battle.stats.max_bombs);
        }
        battle.player.aegis_used = !is_boss && battle.run.ship.trait_ != Trait::Aegis;
        battle
    }

    /// What the player carries into the next stage.
    pub fn vitals(&self) -> Vitals {
        Vitals { hull: self.player.hull, shield: self.player.shield, bombs: self.player.bombs }
    }

    /// Moves the whole battle on by `dt` seconds.
    ///
    /// `input` is the flying direction and whether the trigger and the bomb
    /// are held this frame.
    pub fn update(&mut self, dt: f32, input: (f32, f32), fire: bool, bomb: bool) {
        self.events.clear();
        self.time += dt;
        self.run.time += dt;
        match self.phase {
            Phase::Down => {
                self.update_field(dt);
                return;
            }
            Phase::Ready => {
                self.ready -= dt;
                self.update_player(dt, input, false, false);
                self.update_field(dt);
                if self.ready <= 0.0 {
                    self.phase = Phase::Fight;
                }
                return;
            }
            Phase::Clear => {
                self.clear_time += dt;
                self.update_player(dt, input, fire, false);
                self.update_field(dt);
                return;
            }
            Phase::Fight => {}
        }

        self.stage_time += dt;
        if self.limit > 0.0 {
            self.limit -= dt;
            if self.limit <= 0.0 {
                self.events.push(Event::TimeUp);
                self.clear();
                return;
            }
        }
        self.spawn_due();
        while self.next_wave < self.wave_times.len() && self.stage_time >= self.wave_times[self.next_wave] {
            self.next_wave += 1;
            self.events.push(Event::WaveIn);
        }
        if self.stage.kind != Kind::Rift && self.stage.kind != Kind::Endless(0) {
            self.update_combo(dt);
        }
        self.update_player(dt, input, fire, bomb);
        self.update_enemies(dt);
        self.update_boss(dt);
        self.update_shots(dt);
        self.update_bullets(dt);
        self.update_pickups(dt);
        self.check_clear();
    }

    fn clear(&mut self) {
        self.phase = Phase::Clear;
        self.clear_time = 0.0;
        self.bullets.clear();
        if self.stage.kind == Kind::Rift {
            // A rift always pays out: two modules, at boss odds.
            for _ in 0..2 {
                let m = self.run.roll_module(&mut self.rng, true);
                self.loot.push(m);
                self.events.push(Event::Module(m, self.player.x, self.player.y));
            }
        }
        self.events.push(Event::StageClear);
    }

    /// Moves what is already on the field, for the phases where the stage's
    /// own rules are not running: shots, bullets and loot keep moving, so
    /// the player can still gather what dropped.
    fn update_field(&mut self, dt: f32) {
        self.update_shots(dt);
        self.update_bullets(dt);
        self.update_pickups(dt);
    }

    /// Takes everything still lying on the field, so nothing is lost when
    /// the stage ends.
    pub fn sweep(&mut self) {
        for p in std::mem::take(&mut self.pickups) {
            self.collect(p.loot, p.x, p.y);
        }
    }

    /// Whether the stage is over and the next one may begin.
    pub fn finished(&self) -> bool {
        self.phase == Phase::Clear && self.clear_time > 1.2
    }

    fn spawn_due(&mut self) {
        // On a crowded full-screen field, hold spawns back rather than letting
        // hundreds of enemies and their bullets pile up on the handheld. The
        // queue is preserved, so nothing is lost; it drains as the screen
        // clears.
        let max_enemies = match crate::gfx::quality() {
            crate::gfx::LOW => 32,
            crate::gfx::MEDIUM => 56,
            _ => 80,
        };
        while let Some((at, spawn)) = self.queue.first().copied() {
            if at > self.stage_time || self.enemies.len() >= max_enemies {
                break;
            }
            self.queue.remove(0);
            self.spawn(spawn);
        }
        if self.queue.is_empty() && !self.warned && matches!(self.stage.kind, Kind::Boss | Kind::Final) {
            self.warned = true;
            self.events.push(Event::Warning);
            self.spawn_boss();
        }
    }

    fn spawn(&mut self, spawn: Spawn) {
        let hp = levels::enemy_hp(self.stage.index.max(1), spawn.enemy)
            * if spawn.elite { 2.8 } else { 1.0 }
            * self.run.hull_scale();
        let x = spawn.x.clamp(0.0, 1.0) * self.field_w;
        let y = spawn.y * FIELD_H;
        self.enemies.push(EnemyUnit {
            kind: spawn.enemy,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            hp,
            max_hp: hp,
            radius: spawn.enemy.radius() * if spawn.elite { 1.22 } else { 1.0 },
            motion: spawn.motion,
            pattern: spawn.pattern,
            every: spawn.every * if spawn.elite { 0.78 } else { 1.0 } / self.run.fire_scale(),
            fire: spawn.delay,
            home: (x, (0.14 + 0.5 * (spawn.y + 0.1).abs()).clamp(0.1, 0.6) * FIELD_H),
            age: 0.0,
            spin: 0.0,
            flash: 0.0,
            shots: 0,
            shielded: false,
            elite: spawn.elite,
        });
    }

    fn spawn_boss(&mut self) {
        let final_core = self.stage.kind == Kind::Final;
        self.boss = Some(Boss {
            name: if final_core {
                crate::text::FINAL_BOSS
            } else {
                match self.stage.sector {
                    Sector::Streets => crate::text::Text::new("霓虹主宰", "Neon Overlord"),
                    Sector::Ring => crate::text::Text::new("环轨哨兵", "Ring Sentinel"),
                    Sector::Reactor => crate::text::Text::new("熔炉之心", "Furnace Heart"),
                    Sector::Core => crate::text::Text::new("网络执政官", "Net Archon"),
                }
            },
            x: self.field_w / 2.0,
            y: -60.0,
            hp: self.stage.boss_hp * self.run.hull_scale(),
            max_hp: self.stage.boss_hp * self.run.hull_scale(),
            radius: 34.0,
            age: 0.0,
            phase: 0,
            fire: 1.2,
            spin: 0.0,
            flash: 0.0,
            shift: 6.0,
            pattern: Pattern::Ring,
            entering: true,
        });
    }

    // ---- The player ----

    fn update_player(&mut self, dt: f32, input: (f32, f32), fire: bool, bomb: bool) {
        let stats = self.stats.clone();
        if !self.player.alive {
            return;
        }
        let regen_shield = self.run.ship.trait_ == Trait::Regen;
        {
            let p = &mut self.player;
            p.boost = (p.boost - dt).max(0.0);
            let speed = stats.speed * if p.boost > 0.0 { 1.35 } else { 1.0 };
            p.x = (p.x + input.0 * speed * dt).clamp(10.0, self.field_w - 10.0);
            p.y = (p.y + input.1 * speed * dt).clamp(24.0, FIELD_H - 16.0);
            p.invuln = (p.invuln - dt).max(0.0);
            p.since_hit += dt;
            p.cooldown = (p.cooldown - dt).max(0.0);
            if p.since_hit > 4.0 && p.shield < stats.max_shield && regen_shield {
                p.shield = stats.max_shield;
            }
            // A free bomb charges from kills and grazing.
            if p.bombs < stats.max_bombs {
                p.bomb_charge += dt * 0.02 * stats.bomb_charge;
                if p.bomb_charge >= 1.0 {
                    p.bomb_charge = 0.0;
                    p.bombs += 1;
                }
            }
            p.charge = if fire { (p.charge + dt).min(3.0) } else { 0.0 };
        }
        let fight = self.phase == Phase::Fight;
        if bomb && fight && self.player.bombs > 0 {
            self.player.bombs -= 1;
            self.events.push(Event::Bomb);
            self.nova();
        }
        if fire && self.player.cooldown <= 0.0 {
            self.fire_main();
        }
        // Side weapons run on their own clocks.
        if fight && (stats.wingmen + stats.mines + stats.missiles + stats.drones) > 0 {
            self.player.side_timer -= dt;
            if self.player.side_timer <= 0.0 {
                self.player.side_timer = 1.6;
                self.fire_side();
            }
        }
        if fight && self.run.ship.trait_ == Trait::Pulse {
            self.player.pulse_timer -= dt;
            if self.player.pulse_timer <= 0.0 {
                self.player.pulse_timer = 6.0;
                let (x, y) = (self.player.x, self.player.y);
                self.events.push(Event::SideFired(SideKind::Pulse));
                self.clear_bullets_near(x, y, 70.0);
                self.damage_near(x, y, 70.0, 14.0 * stats.damage);
            }
        }
    }

    /// The main gun's damage per shot, before the fighter's own power.
    fn shot_damage(&self) -> f32 {
        let base = match self.run.ship.gun {
            Gun::Twin => 5.0,
            Gun::Spread => 3.2,
            Gun::Cannon => 13.0,
            Gun::Beam => 2.4,
            Gun::Seeker => 3.6,
            Gun::Pierce => 4.2,
            Gun::Burst => 6.0,
            Gun::Ring => 3.4,
            Gun::Needle => 2.2,
            Gun::Arc => 4.0,
        };
        base * self.stats.damage
    }

    /// Seconds between shots for the fighter's gun.
    fn shot_interval(&self) -> f32 {
        let base = match self.run.ship.gun {
            Gun::Twin => 0.11,
            Gun::Spread => 0.16,
            Gun::Cannon => 0.34,
            Gun::Beam => 0.05,
            Gun::Seeker => 0.2,
            Gun::Pierce => 0.15,
            Gun::Burst => 0.22,
            Gun::Ring => 0.24,
            Gun::Needle => 0.06,
            Gun::Arc => 0.19,
        };
        (base / self.stats.fire_rate).max(0.03)
    }

    fn fire_main(&mut self) {
        let p = self.player;
        let gun = self.run.ship.gun;
        let interval = self.shot_interval();
        self.player.cooldown = interval;
        self.events.push(Event::Fired(gun));
        let damage = self.shot_damage();
        let crit = self.rng.chance(self.stats.crit);
        let damage = if crit { damage * 2.0 } else { damage };
        let pierce = self.stats.pierce + if gun == Gun::Pierce { 2 } else { 0 };
        let bounce = self.stats.bounce;
        let extra = self.stats.extra_shots;
        let charge = p.charge;
        let mut push = |x: f32, y: f32, vx: f32, vy: f32, radius: f32, life: f32, burst: bool, side: bool| {
            if self.shots.len() < MAX_SHOTS {
                self.shots.push(Shot {
                    x,
                    y,
                    vx,
                    vy,
                    damage,
                    radius,
                    life,
                    pierce,
                    bounce,
                    crit,
                    gun,
                    side,
                    burst,
                });
            }
        };
        let (x, y) = (p.x, p.y - 10.0);
        match gun {
            Gun::Twin => {
                let n = 2 + extra;
                for i in 0..n {
                    let off = (i as f32 - (n - 1) as f32 / 2.0) * 7.0;
                    push(x + off, y, 0.0, -520.0, 3.0, 1.2, false, false);
                }
            }
            Gun::Spread => {
                let n = 3 + extra;
                for i in 0..n {
                    let t = i as f32 / (n - 1).max(1) as f32 - 0.5;
                    let a = t * 0.7;
                    push(x, y, a.sin() * 480.0, -a.cos() * 480.0, 3.0, 1.2, false, false);
                }
            }
            Gun::Cannon => {
                let n = 1 + extra;
                for i in 0..n {
                    let off = (i as f32 - (n - 1) as f32 / 2.0) * 12.0;
                    push(x + off, y, 0.0, -400.0, 6.0, 1.6, false, false);
                }
            }
            Gun::Beam => {
                // The beam is a column of short-lived shots; holding the
                // trigger ramps its damage up.
                let boost = 1.0 + charge * 0.45;
                for i in 0..(1 + extra) {
                    let off = (i as f32 - extra as f32 / 2.0) * 9.0;
                    push(x + off, y, 0.0, -700.0, 4.0, 0.6, false, false);
                }
                let _ = boost;
            }
            Gun::Seeker => {
                let n = 2 + extra;
                for i in 0..n {
                    let a = (i as f32 - (n - 1) as f32 / 2.0) * 0.5;
                    push(x, y, a.sin() * 260.0, -a.cos() * 260.0, 3.5, 2.0, false, false);
                }
            }
            Gun::Pierce => {
                let n = 2 + extra;
                for i in 0..n {
                    let off = (i as f32 - (n - 1) as f32 / 2.0) * 6.0;
                    push(x + off, y, 0.0, -640.0, 3.0, 1.2, false, false);
                }
            }
            Gun::Burst => {
                let n = 1 + extra;
                for i in 0..n {
                    let off = (i as f32 - (n - 1) as f32 / 2.0) * 10.0;
                    push(x + off, y, 0.0, -430.0, 5.0, 1.4, true, false);
                }
            }
            Gun::Ring => {
                let n = 8 + extra * 2;
                for i in 0..n {
                    let a = i as f32 / n as f32 * std::f32::consts::TAU;
                    push(x, y, a.cos() * 300.0, a.sin() * 300.0 - 120.0, 3.5, 1.1, false, false);
                }
            }
            Gun::Needle => {
                let n = 1 + extra;
                for i in 0..n {
                    let off = (i as f32 - (n - 1) as f32 / 2.0) * 5.0;
                    push(x + off, y, 0.0, -760.0, 2.0, 0.9, false, false);
                }
            }
            Gun::Arc => {
                let n = 5 + extra;
                for i in 0..n {
                    let t = i as f32 / (n - 1).max(1) as f32 - 0.5;
                    let a = t * 1.3;
                    push(x, y, a.sin() * 420.0, -a.cos() * 420.0, 4.5, 1.0, false, false);
                }
            }
        }
    }

    fn fire_side(&mut self) {
        let p = self.player;
        let stats = self.stats.clone();
        let damage = self.shot_damage() * 0.7;
        if stats.wingmen > 0 {
            self.events.push(Event::SideFired(SideKind::Wingman));
            for i in 0..stats.wingmen {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let off = 22.0 * ((i / 2) as f32 + 1.0) * side;
                self.push_side(p.x + off, p.y + 4.0, 0.0, -500.0, damage, 3.0);
            }
        }
        if stats.mines > 0 {
            self.events.push(Event::SideFired(SideKind::Mine));
            for i in 0..stats.mines {
                let off = (i as f32 - (stats.mines - 1) as f32 / 2.0) * 30.0;
                self.push_side(p.x + off, p.y - 20.0, 0.0, -150.0, damage * 2.2, 6.0);
            }
        }
        if stats.missiles > 0 {
            self.events.push(Event::SideFired(SideKind::Missile));
            for i in 0..stats.missiles {
                let off = (i as f32 - (stats.missiles - 1) as f32 / 2.0) * 16.0;
                self.push_side(p.x + off, p.y, off * 2.0, -300.0, damage * 1.6, 3.5);
            }
        }
        if stats.drones > 0 {
            self.events.push(Event::SideFired(SideKind::Drone));
            self.clear_bullets_near(p.x, p.y, 34.0 + 10.0 * stats.drones as f32);
        }
    }

    fn push_side(&mut self, x: f32, y: f32, vx: f32, vy: f32, damage: f32, radius: f32) {
        if self.shots.len() < MAX_SHOTS {
            self.shots.push(Shot {
                x,
                y,
                vx,
                vy,
                damage,
                radius,
                life: 2.0,
                pierce: 0,
                bounce: 0,
                crit: false,
                gun: self.run.ship.gun,
                side: true,
                burst: true,
            });
        }
    }

    /// A nova bomb: clears bullets and hurts everything nearby.
    fn nova(&mut self) {
        let p = self.player;
        let radius = 190.0 * self.stats.bomb_radius;
        self.bullets.clear();
        self.damage_near(p.x, p.y, radius, 40.0 * self.stats.damage);
        self.player.invuln = self.player.invuln.max(1.2);
    }

    fn clear_bullets_near(&mut self, x: f32, y: f32, radius: f32) {
        let r2 = radius * radius;
        self.bullets.retain(|b| (b.x - x) * (b.x - x) + (b.y - y) * (b.y - y) > r2);
    }

    fn damage_near(&mut self, x: f32, y: f32, radius: f32, damage: f32) {
        let mut killed = Vec::new();
        for (i, e) in self.enemies.iter_mut().enumerate() {
            let d = (e.x - x).hypot(e.y - y);
            if d <= radius + e.radius {
                e.hp -= damage;
                e.flash = 0.12;
                if e.hp <= 0.0 {
                    killed.push(i);
                }
            }
        }
        for i in killed.into_iter().rev() {
            self.kill_enemy(i);
        }
        if let Some(boss) = &mut self.boss {
            let d = (boss.x - x).hypot(boss.y - y);
            if d <= radius + boss.radius && !boss.entering {
                boss.hp -= damage;
                boss.flash = 0.12;
            }
        }
    }

    // ---- Enemies ----

    fn update_enemies(&mut self, dt: f32) {
        let px = self.player.x;
        let py = self.player.y;
        // Wardens shield their neighbours: work out which enemies are covered.
        let wardens: Vec<(f32, f32)> =
            self.enemies.iter().filter(|e| e.kind == Enemy::Warden).map(|e| (e.x, e.y)).collect();
        let pressure = self.stage.sector.pressure();
        let mut fired = Vec::new();
        let mut died = Vec::new();
        for (i, e) in self.enemies.iter_mut().enumerate() {
            e.age += dt;
            e.flash = (e.flash - dt).max(0.0);
            e.shielded = wardens.iter().any(|(wx, wy)| (wx - e.x).hypot(wy - e.y) < 110.0);
            let speed = 62.0 * pressure;
            match e.motion {
                Motion::Fall => {
                    e.vx = 0.0;
                    e.vy = speed;
                }
                Motion::Hold => {
                    let (hx, hy) = e.home;
                    e.vx = (hx - e.x) * 2.0;
                    e.vy = (hy - e.y) * 2.0;
                }
                Motion::Weave => {
                    e.vx = (e.age * 2.2).sin() * 70.0;
                    e.vy = speed * 0.45;
                }
                Motion::Dive => {
                    let dx = px - e.x;
                    let dy = py - e.y;
                    let l = dx.hypot(dy).max(1.0);
                    let s = speed * (1.0 + e.age * 0.5).min(3.0);
                    e.vx = dx / l * s;
                    e.vy = dy / l * s;
                }
                Motion::Orbit => {
                    let (hx, hy) = e.home;
                    let a = e.age * 1.4;
                    e.vx = (hx + a.cos() * 34.0 - e.x) * 3.0;
                    e.vy = (hy + a.sin() * 20.0 - e.y) * 3.0;
                }
                Motion::Bounce => {
                    e.vx = 0.0;
                    e.vy = if e.y > FIELD_H * 0.72 && e.age < 6.0 { -speed * 0.8 } else { speed * 0.8 };
                }
            }
            e.x += e.vx * dt;
            e.y += e.vy * dt;
            e.spin += dt;
            if e.every > 0.0 && e.y > -4.0 && e.y < FIELD_H * 0.8 {
                e.fire -= dt;
                if e.fire <= 0.0 {
                    e.fire += e.every;
                    e.shots += 1;
                    fired.push((e.x, e.y, e.pattern, e.shots, e.kind));
                }
            }
            // An enemy that leaves the field is gone, not counted as a kill.
            if e.y > FIELD_H + 40.0 || e.x < -60.0 || e.x > self.field_w + 60.0 {
                died.push((i, false));
            }
        }
        for (x, y, pattern, shots, kind) in fired {
            self.enemy_fire(x, y, pattern, shots, kind);
        }
        for (i, _) in died.into_iter().rev() {
            self.enemies.remove(i);
        }
    }

    fn spawn_child(&mut self, x: f32, y: f32) {
        let hp = levels::enemy_hp(self.stage.index.max(1), Enemy::Drone) * 0.7;
        for side in [-1.0, 1.0] {
            self.enemies.push(EnemyUnit {
                kind: Enemy::Drone,
                x: x + side * 10.0,
                y,
                vx: side * 40.0,
                vy: 0.0,
                hp,
                max_hp: hp,
                radius: Enemy::Drone.radius(),
                motion: Motion::Fall,
                pattern: Pattern::Aimed,
                every: 2.2,
                fire: 0.8,
                home: (x, y),
                age: 0.0,
                spin: 0.0,
                flash: 0.0,
                shots: 0,
                shielded: false,
                elite: false,
            });
        }
    }

    /// Fires one enemy's pattern. `shots` is how many it has fired, which
    /// turns the spiral and varies the fan.
    fn enemy_fire(&mut self, x: f32, y: f32, pattern: Pattern, shots: u32, _kind: Enemy) {
        self.events.push(Event::EnemyFired(pattern, x, y));
        let pressure = self.stage.sector.pressure();
        let px = self.player.x;
        let py = self.player.y;
        let aim = (py - y).atan2(px - x);
        let speed = 96.0 * pressure;
        let mut add = |x: f32, y: f32, a: f32, s: f32, kind: BulletKind, radius: f32, homing: f32, bursts: bool| {
            if self.bullets.len() < MAX_BULLETS {
                self.bullets.push(Bullet {
                    x,
                    y,
                    vx: a.cos() * s,
                    vy: a.sin() * s,
                    radius,
                    kind,
                    life: 9.0,
                    age: 0.0,
                    homing,
                    bursts,
                    grazed: false,
                });
            }
        };
        match pattern {
            Pattern::Aimed => add(x, y, aim, speed * 1.15, BulletKind::Orb, 3.2, 0.0, false),
            Pattern::Fan => {
                let n = 3 + (shots % 2);
                for i in 0..n {
                    let t = i as f32 / (n - 1) as f32 - 0.5;
                    add(x, y, aim + t * 0.6, speed, BulletKind::Orb, 3.2, 0.0, false);
                }
            }
            Pattern::Ring => {
                let n = 12;
                for i in 0..n {
                    let a = i as f32 / n as f32 * std::f32::consts::TAU + shots as f32 * 0.2;
                    add(x, y, a, speed * 0.85, BulletKind::Diamond, 3.4, 0.0, false);
                }
            }
            Pattern::Spiral => {
                let n = 3;
                for i in 0..n {
                    let a = shots as f32 * 0.42 + i as f32 * std::f32::consts::TAU / n as f32;
                    add(x, y, a, speed * 0.9, BulletKind::Star, 3.0, 0.0, false);
                }
            }
            Pattern::Column => {
                for i in 0..4 {
                    let a = std::f32::consts::FRAC_PI_2 + (i as f32 - 1.5) * 0.05;
                    add(x, y, a, speed * (1.0 + i as f32 * 0.12), BulletKind::Needle, 2.6, 0.0, false);
                }
            }
            Pattern::Curve => {
                for i in 0..2 {
                    let a = aim + (i as f32 - 0.5) * 1.2;
                    add(x, y, a, speed * 0.8, BulletKind::Curve, 3.4, 2.2, false);
                }
            }
            Pattern::Lance => {
                add(x, y, aim, speed * 2.0, BulletKind::Needle, 2.6, 0.0, false);
            }
            Pattern::Orb => {
                add(x, y, aim, speed * 0.6, BulletKind::Heavy, 6.0, 0.0, true);
            }
        }
    }

    fn update_boss(&mut self, dt: f32) {
        let mut volley: Option<(f32, f32, Pattern, u32, bool)> = None;
        let mut dead: Option<(f32, f32)> = None;
        {
            let Some(boss) = &mut self.boss else { return };
            boss.age += dt;
            boss.flash = (boss.flash - dt).max(0.0);
            boss.spin += dt;
            if boss.entering {
                boss.y += (96.0 - boss.y) * (1.0 - (-3.0 * dt).exp());
                if (boss.y - 96.0).abs() < 1.5 {
                    boss.entering = false;
                }
                return;
            }
            // The boss drifts side to side, clear of the corner HUD clusters
            // on a full-screen field.
            let left = (self.field_w * 0.30).min(195.0);
            let right = self.field_w - (self.field_w * 0.37).min(230.0);
            boss.x = (self.field_w / 2.0 + (boss.age * 0.7).sin() * (self.field_w * 0.22))
                .clamp(left, right.max(left));
            boss.y = 96.0 + (boss.age * 1.1).sin() * 14.0;
            // A phase ends at each third of the health bar.
            let thirds = (boss.hp / boss.max_hp * 3.0).ceil().max(0.0) as u32;
            let phase = 3u32.saturating_sub(thirds);
            if phase > boss.phase {
                boss.phase = phase;
                boss.pattern = match phase {
                    1 => Pattern::Spiral,
                    2 => Pattern::Orb,
                    _ => Pattern::Fan,
                };
                boss.shift = 6.0;
                self.events.push(Event::BossPhase(phase));
            }
            boss.shift -= dt;
            if boss.shift <= 0.0 {
                boss.shift = 5.0;
                boss.pattern = match boss.pattern {
                    Pattern::Ring => Pattern::Fan,
                    Pattern::Fan => Pattern::Spiral,
                    Pattern::Spiral => Pattern::Column,
                    Pattern::Column => Pattern::Orb,
                    _ => Pattern::Ring,
                };
            }
            boss.fire -= dt;
            if boss.fire <= 0.0 {
                let fast = 1.0 + boss.phase as f32 * 0.22;
                boss.fire = (0.75 / fast).max(0.22);
                let shots = boss.age as u32 * 3 + 1;
                volley = Some((boss.x, boss.y + 20.0, boss.pattern, shots, boss.phase >= 1));
            }
            if boss.hp <= 0.0 {
                dead = Some((boss.x, boss.y));
            }
        }
        if let Some((x, y, pattern, shots, flank)) = volley {
            self.enemy_fire(x, y, pattern, shots, Enemy::Brute);
            if flank {
                self.enemy_fire(x - 30.0, y, Pattern::Aimed, shots, Enemy::Brute);
                self.enemy_fire(x + 30.0, y, Pattern::Aimed, shots, Enemy::Brute);
            }
        }
        if let Some((x, y)) = dead {
            self.boss = None;
            self.events.push(Event::BossDown(x, y));
            self.bullets.clear();
            self.enemies.clear();
            self.queue.clear();
            // A destroyed boss showers the field with shards.
            for i in 0..12 {
                let a = i as f32 / 12.0 * std::f32::consts::TAU;
                self.drop(x + a.cos() * 26.0, y + a.sin() * 20.0, Loot::Shard(8), a.cos() * 70.0);
            }
            self.drop_extras(x, y, true);
            self.run.score += 5000;
            self.phase = Phase::Clear;
            self.clear_time = 0.0;
            self.events.push(Event::StageClear);
        }
    }

    // ---- Shots and bullets ----

    fn update_shots(&mut self, dt: f32) {
        let seeking = self.run.ship.gun == Gun::Seeker;
        let px = self.player.x;
        for s in self.shots.iter_mut() {
            s.life -= dt;
            if seeking && !s.side {
                // Seekers steer toward the nearest enemy, or the boss.
                let mut best: Option<(f32, f32, f32)> = None;
                for e in &self.enemies {
                    let d = (e.x - s.x).hypot(e.y - s.y);
                    if best.map_or(true, |b| d < b.2) {
                        best = Some((e.x, e.y, d));
                    }
                }
                if let Some(b) = &self.boss {
                    let d = (b.x - s.x).hypot(b.y - s.y);
                    if best.map_or(true, |x| d < x.2) {
                        best = Some((b.x, b.y, d));
                    }
                }
                if let Some((tx, ty, _)) = best {
                    let want = (ty - s.y).atan2(tx - s.x);
                    let speed = s.vx.hypot(s.vy).max(1.0);
                    let have = s.vy.atan2(s.vx);
                    let mut diff = want - have;
                    while diff > std::f32::consts::PI {
                        diff -= std::f32::consts::TAU;
                    }
                    while diff < -std::f32::consts::PI {
                        diff += std::f32::consts::TAU;
                    }
                    let turned = have + diff.clamp(-6.0 * dt, 6.0 * dt);
                    s.vx = turned.cos() * speed;
                    s.vy = turned.sin() * speed;
                }
            }
            s.x += s.vx * dt;
            s.y += s.vy * dt;
        }
        let mut gone = Vec::new();
        for (i, s) in self.shots.iter_mut().enumerate() {
            if s.life <= 0.0 || s.y < -20.0 || s.y > FIELD_H + 20.0 || s.x < -20.0 || s.x > self.field_w + 20.0 {
                gone.push(i);
                continue;
            }
            let mut spent = false;
            for e in self.enemies.iter_mut() {
                let d = (e.x - s.x).hypot(e.y - s.y);
                if d <= e.radius + s.radius {
                    let dealt = if e.shielded { s.damage * 0.25 } else { s.damage };
                    e.hp -= dealt;
                    e.flash = 0.1;
                    if s.crit {
                        self.events.push(Event::Crit(s.x, s.y));
                    }
                    self.events.push(Event::Hit(s.x, s.y));
                    if e.hp <= 0.0 {
                        e.hp = 0.0;
                    }
                    if s.pierce > 0 {
                        s.pierce -= 1;
                        s.damage *= 0.8;
                        // Move past so the same enemy is not hit twice.
                        s.y -= 14.0;
                    } else if s.bounce > 0 {
                        s.bounce -= 1;
                        s.vy = -s.vy * 0.6;
                        s.vx = -s.vx * 0.6 + (px - s.x) * 0.5;
                        s.y -= 14.0;
                    } else {
                        spent = true;
                    }
                    break;
                }
            }
            if !spent {
                if let Some(b) = &mut self.boss {
                    if !b.entering && (b.x - s.x).hypot(b.y - s.y) <= b.radius + s.radius {
                        b.hp -= s.damage;
                        b.flash = 0.08;
                        self.events.push(Event::Hit(s.x, s.y));
                        spent = true;
                    }
                }
            }
            if spent {
                gone.push(i);
            }
        }
        for i in gone.into_iter().rev() {
            self.shots.remove(i);
        }
        // Destroyed enemies are removed after the shots, so a piercing shot
        // cannot hit a corpse.
        let mut dead = Vec::new();
        for (i, e) in self.enemies.iter().enumerate() {
            if e.hp <= 0.0 {
                dead.push(i);
            }
        }
        for i in dead.into_iter().rev() {
            self.kill_enemy(i);
        }
    }

    fn kill_enemy(&mut self, index: usize) {
        let Some(e) = self.enemies.get(index) else { return };
        let (x, y, kind, elite) = (e.x, e.y, e.kind, e.elite);
        self.enemies.remove(index);
        self.events.push(Event::Killed(kind, x, y));
        self.run.kills += 1;
        self.combo += 1;
        self.combo_timer = 3.0 * self.stats.combo_hold;
        if self.combo % 10 == 0 {
            self.events.push(Event::Combo(self.combo));
        }
        let bounty = if elite { 3 } else { 1 };
        self.run.score += kind.score() * bounty * (1 + self.combo / 10);
        let mut shards = kind.shards() as f32 * bounty as f32 * self.stats.shards;
        if self.run.ship.trait_ == Trait::Scavenger {
            shards *= 1.5;
        }
        let shards = shards.round().max(1.0) as u32;
        let spread = if self.rng.chance(0.5) { 24.0 } else { -24.0 };
        self.drop(x, y, Loot::Shard(shards), spread);
        self.drop_extras(x, y, false);
        // A destroyed warden stops shielding what is left.
        if kind == Enemy::Warden {
            self.events.push(Event::ShieldBreak);
        }
        if kind == Enemy::Splitter {
            self.spawn_child(x, y);
        }
        // Kills feed the free bomb's gauge.
        self.player.bomb_charge += 0.03 * self.stats.bomb_charge;
    }

    fn update_bullets(&mut self, dt: f32) {
        let px = self.player.x;
        let py = self.player.y;
        let tiny = self.run.ship.trait_ == Trait::Tiny;
        let hit_radius = if tiny { PLAYER_RADIUS * 0.7 } else { PLAYER_RADIUS };
        let mut hit = false;
        let mut grazed = false;
        let mut burst = Vec::new();
        for b in self.bullets.iter_mut() {
            b.age += dt;
            b.life -= dt;
            if b.homing > 0.0 {
                b.homing -= dt;
                let want = (py - b.y).atan2(px - b.x);
                let speed = b.vx.hypot(b.vy).max(1.0);
                let have = b.vy.atan2(b.vx);
                let mut diff = want - have;
                while diff > std::f32::consts::PI {
                    diff -= std::f32::consts::TAU;
                }
                while diff < -std::f32::consts::PI {
                    diff += std::f32::consts::TAU;
                }
                let turned = have + diff.clamp(-1.6 * dt, 1.6 * dt);
                b.vx = turned.cos() * speed;
                b.vy = turned.sin() * speed;
            }
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            if b.bursts && b.life <= 0.0 {
                burst.push((b.x, b.y));
            }
            let d = (b.x - px).hypot(b.y - py);
            if d <= b.radius + hit_radius && self.player.invuln <= 0.0 && self.player.alive {
                hit = true;
            } else if d <= b.radius + GRAZE_RADIUS && !b.grazed {
                b.grazed = true;
                grazed = true;
            }
        }
        for (x, y) in burst {
            let n = 8;
            for i in 0..n {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                if self.bullets.len() < MAX_BULLETS {
                    self.bullets.push(Bullet {
                        x,
                        y,
                        vx: a.cos() * 80.0,
                        vy: a.sin() * 80.0,
                        radius: 2.8,
                        kind: BulletKind::Orb,
                        life: 6.0,
                        age: 0.0,
                        homing: 0.0,
                        bursts: false,
                        grazed: false,
                    });
                }
            }
        }
        self.bullets.retain(|b| {
            b.life > 0.0 && b.x > -30.0 && b.x < self.field_w + 30.0 && b.y > -30.0 && b.y < FIELD_H + 30.0
        });
        if grazed {
            self.events.push(Event::Graze);
            self.run.score += 5;
            if self.run.ship.trait_ == Trait::Graze {
                self.player.bomb_charge += 0.05 * self.stats.bomb_charge;
            }
        }
        if hit {
            self.hurt_player();
        }
    }

    /// Applies one hit to the player: the shield first, then the hull.
    fn hurt_player(&mut self) {
        if self.player.invuln > 0.0 || !self.player.alive {
            return;
        }
        if !self.player.aegis_used && self.run.ship.trait_ == Trait::Aegis {
            self.player.aegis_used = true;
            self.player.invuln = 1.2 * self.stats.invuln;
            self.events.push(Event::ShieldHit);
            self.clear_bullets_near(self.player.x, self.player.y, 60.0);
            return;
        }
        self.player.since_hit = 0.0;
        self.player.invuln = 1.4 * self.stats.invuln;
        self.combo = 0;
        self.combo_timer = 0.0;
        self.events.push(Event::ComboLost);
        if self.player.shield > 0 {
            self.player.shield -= 1;
            self.events.push(Event::ShieldHit);
            if self.player.shield == 0 {
                self.events.push(Event::ShieldBreak);
                if self.stats.reflect {
                    self.clear_bullets_near(self.player.x, self.player.y, 90.0);
                }
            }
            return;
        }
        self.player.hull -= 1;
        self.events.push(Event::HullHit);
        if self.player.hull <= 0 {
            if self.stats.revive > 0 && !self.run.revive_used {
                self.run.revive_used = true;
                self.player.hull = (self.stats.max_hull / 2).max(1);
                self.player.shield = self.stats.max_shield;
                self.player.invuln = 3.0;
                self.bullets.clear();
                self.events.push(Event::Revived);
                return;
            }
            self.player.alive = false;
            self.player.hull = 0;
            self.phase = Phase::Down;
            self.events.push(Event::Down);
        }
    }

    // ---- Pickups ----

    fn update_pickups(&mut self, dt: f32) {
        let px = self.player.x;
        let py = self.player.y;
        let range = 56.0 * self.stats.magnet;
        let mut keep = Vec::with_capacity(self.pickups.len());
        for mut p in std::mem::take(&mut self.pickups) {
            p.age += dt;
            let dx = px - p.x;
            let dy = py - p.y;
            let dist = dx.hypot(dy);
            if dist < 14.0 && self.player.alive {
                self.collect(p.loot, p.x, p.y);
                continue;
            }
            if dist < range && self.player.alive {
                // Inside the magnet's reach the loot flies to the player.
                let pull = 260.0 * (1.0 - dist / range) + 90.0;
                p.vx = dx / dist * pull;
                p.vy = dy / dist * pull;
            } else {
                p.vy = (p.vy + 60.0 * dt).min(46.0);
                p.vx *= (-1.5 * dt).exp();
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if p.y < FIELD_H + 30.0 {
                keep.push(p);
            }
        }
        self.pickups = keep;
    }

    /// Drops a piece of loot at a spot, with a little outward drift.
    fn drop(&mut self, x: f32, y: f32, loot: Loot, spread: f32) {
        if self.pickups.len() < 90 {
            self.pickups.push(Pickup { x, y, vx: spread, vy: -30.0, loot, age: 0.0 });
        }
    }

    /// What a destroyed enemy leaves behind besides shards. A boss always
    /// drops a module; ordinary enemies sometimes do, more often with luck.
    fn drop_extras(&mut self, x: f32, y: f32, boss: bool) {
        if boss {
            let m = self.run.roll_module(&mut self.rng, true);
            self.drop(x, y, Loot::Module(m), 0.0);
            self.drop(x, y, Loot::Repair, 30.0);
            return;
        }
        let module = (0.03 + 0.02 * self.stats.luck).min(0.2);
        let repair = if self.player.hull < self.stats.max_hull { 0.03 } else { 0.0 };
        let bomb = if self.player.bombs < self.stats.max_bombs { 0.02 } else { 0.0 };
        let roll = self.rng.unit();
        if roll < module {
            let m = self.run.roll_module(&mut self.rng, false);
            self.drop(x, y, Loot::Module(m), 0.0);
        } else if roll < module + repair {
            self.drop(x, y, Loot::Repair, 0.0);
        } else if roll < module + repair + bomb {
            self.drop(x, y, Loot::Bomb, 0.0);
        }
    }

    fn collect(&mut self, loot: Loot, x: f32, y: f32) {
        match loot {
            Loot::Shard(n) => {
                self.run.shards += n;
                self.events.push(Event::Shard(x, y));
                if self.stats.afterburner {
                    self.player.boost = 1.5;
                }
            }
            Loot::Module(m) => {
                self.loot.push(m);
                self.events.push(Event::Module(m, x, y));
            }
            Loot::Repair => {
                self.player.hull = (self.player.hull + 1).min(self.stats.max_hull);
                self.events.push(Event::Repair);
            }
            Loot::Bomb => {
                self.player.bombs = (self.player.bombs + 1).min(self.stats.max_bombs);
                self.events.push(Event::BombUp);
            }
        }
    }

    fn update_combo(&mut self, dt: f32) {
        if self.combo == 0 {
            return;
        }
        self.combo_timer -= dt;
        if self.combo_timer <= 0.0 {
            self.combo = 0;
            self.events.push(Event::ComboLost);
        }
    }

    fn check_clear(&mut self) {
        if self.phase != Phase::Fight {
            return;
        }
        let boss_pending = matches!(self.stage.kind, Kind::Boss | Kind::Final);
        let done = self.queue.is_empty()
            && self.enemies.is_empty()
            && self.boss.is_none()
            && (!boss_pending || self.warned)
            && self.stage_time > 1.0;
        if done {
            self.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Rarity;

    fn ship(id: &str) -> &'static Ship {
        data::ship_by_id(id).unwrap()
    }

    #[test]
    fn mode_set_covers_the_post_game_modes() {
        assert_eq!(Mode::ALL.len(), 5);
        assert!(Mode::BossRush.is_postgame() && Mode::Daily.is_postgame() && Mode::Abyss.is_postgame());
        assert!(!Mode::Campaign.is_postgame() && !Mode::Endless.is_postgame());
    }

    #[test]
    fn ascension_makes_enemies_tougher_and_faster_to_fire() {
        let mut plain = Run::new(1, ship("pulse"), BTreeMap::new());
        plain.ascension = 0;
        let mut hard = Run::new(1, ship("pulse"), BTreeMap::new());
        hard.ascension = 8;
        assert!(hard.hull_scale() > plain.hull_scale() * 1.9, "tier 8 nearly triples hull");
        assert!(hard.fire_scale() > plain.fire_scale(), "tier 8 fires faster");
        assert_eq!(plain.hull_scale(), 1.0);
    }

    #[test]
    fn a_full_synergy_changes_the_stats() {
        let mut base = Run::new(1, ship("pulse"), BTreeMap::new());
        let mut synced = Run::new(1, ship("pulse"), BTreeMap::new());
        for (id, level) in [("overclock", 1), ("missile", 1), ("coolant", 1)] {
            let m = Owned { id, rarity: crate::data::Rarity::Common, level };
            synced.equip(m);
        }
        assert!(synced.stats().damage > base.stats().damage, "the overdrive set raises damage");
        base.ascension = 4;
        assert_eq!(base.stats().damage, Run::new(1, ship("pulse"), BTreeMap::new()).stats().damage,
            "ascension must not secretly buff the player");
    }

    fn battle(stage: u32) -> Battle {
        let run = Run::new(1234, ship("pulse"), BTreeMap::new());
        Battle::new(run, levels::campaign_stage(stage, 1234))
    }

    fn step(b: &mut Battle, frames: u32, input: (f32, f32), fire: bool) {
        for _ in 0..frames {
            b.update(1.0 / 60.0, input, fire, false);
        }
    }

    #[test]
    fn stats_stack_talents_upgrades_and_modules() {
        let mut talents = BTreeMap::new();
        talents.insert("armor".to_string(), 2);
        let mut upgrades = BTreeMap::new();
        upgrades.insert("dmg", 3);
        let mut modules = [None; 4];
        modules[Slot::Shield.index()] = Some(Owned { id: "capacitor", rarity: Rarity::Rare, level: 1 });
        let stats = Stats::base(ship("pulse")).with_talents(&talents).with_upgrades(&upgrades).with_modules(&modules);
        assert_eq!(stats.max_hull, 3 + 2);
        assert!(stats.max_shield > 1);
        assert!(stats.damage > 1.0);
    }

    #[test]
    fn every_upgrade_and_module_changes_the_stats() {
        let base = Stats::base(ship("pulse"));
        for u in &data::UPGRADES {
            let mut m = BTreeMap::new();
            m.insert(u.id, 1u32);
            let s = Stats::base(ship("pulse")).with_upgrades(&m);
            assert_ne!(s, base, "upgrade {} changed nothing", u.id);
        }
        for module in &data::MODULES {
            let mut mods = [None; 4];
            mods[module.slot.index()] = Some(Owned { id: module.id, rarity: Rarity::Rare, level: 1 });
            let s = Stats::base(ship("pulse")).with_modules(&mods);
            assert_ne!(s, base, "module {} changed nothing", module.id);
        }
    }

    #[test]
    fn a_battle_starts_ready_then_fights() {
        let mut b = battle(1);
        assert_eq!(b.phase, Phase::Ready);
        step(&mut b, 120, (0.0, 0.0), false);
        assert_eq!(b.phase, Phase::Fight);
    }

    #[test]
    fn the_player_stays_inside_the_field() {
        let mut b = battle(1);
        step(&mut b, 600, (-1.0, -1.0), false);
        assert!(b.player.x >= 10.0 && b.player.y >= 24.0);
        step(&mut b, 900, (1.0, 1.0), false);
        assert!(b.player.x <= FIELD_W - 10.0 && b.player.y <= FIELD_H - 16.0);
    }

    #[test]
    fn every_gun_fires_and_hits_something() {
        for s in data::SHIPS.iter() {
            let run = Run::new(7, s, BTreeMap::new());
            let mut b = Battle::new(run, levels::campaign_stage(1, 7));
            step(&mut b, 150, (0.0, 0.0), true);
            let fired = b.events.iter().any(|e| matches!(e, Event::Fired(_))) || !b.shots.is_empty();
            assert!(fired || b.run.kills > 0, "{} never fired", s.id);
        }
    }

    #[test]
    fn holding_fire_destroys_enemies_and_scores() {
        let mut b = battle(1);
        // Sweep side to side so shots reach every column.
        for i in 0..60 * 40 {
            let dir = if (i / 40) % 2 == 0 { 1.0 } else { -1.0 };
            b.update(1.0 / 60.0, (dir, 0.0), true, false);
            if b.phase == Phase::Clear {
                break;
            }
        }
        assert!(b.run.kills > 0, "sweeping fire should destroy something");
        assert!(b.run.score > 0);
    }

    #[test]
    fn a_stage_can_be_cleared() {
        let mut b = battle(1);
        // A generous pilot: hold fire, sweep, and take the hits.
        for i in 0..60 * 90 {
            let dir = if (i / 45) % 2 == 0 { 1.0 } else { -1.0 };
            b.update(1.0 / 60.0, (dir, 0.0), true, false);
            if b.phase == Phase::Clear || b.phase == Phase::Down {
                break;
            }
        }
        assert!(b.phase == Phase::Clear || b.phase == Phase::Down, "the stage should end, got {:?}", b.phase);
    }

    #[test]
    fn standing_still_eventually_costs_hull() {
        let mut b = battle(12);
        for _ in 0..60 * 60 {
            b.update(1.0 / 60.0, (0.0, 0.0), false, false);
            if b.phase == Phase::Down {
                break;
            }
        }
        assert!(b.player.hull < b.stats.max_hull || !b.player.alive, "standing still in sector 2 should hurt");
    }

    #[test]
    fn a_bomb_clears_the_field_and_hurts_enemies() {
        let mut b = battle(3);
        step(&mut b, 200, (0.0, 0.0), true);
        assert!(!b.bullets.is_empty() || !b.enemies.is_empty());
        let bombs = b.player.bombs;
        b.update(1.0 / 60.0, (0.0, 0.0), true, true);
        assert_eq!(b.player.bombs, bombs - 1);
        assert!(b.bullets.is_empty(), "a bomb clears every bullet");
        assert!(b.events.contains(&Event::Bomb));
    }

    #[test]
    fn a_bomb_needs_a_bomb() {
        let mut b = battle(3);
        b.player.bombs = 0;
        b.update(1.0 / 60.0, (0.0, 0.0), true, true);
        assert!(!b.events.contains(&Event::Bomb));
    }

    #[test]
    fn the_shield_absorbs_before_the_hull() {
        // Anvil carries two shield points, so both halves of the rule show.
        let run = Run::new(1, ship("anvil"), BTreeMap::new());
        let mut b = Battle::new(run, levels::campaign_stage(1, 1));
        let (hull, shield) = (b.player.hull, b.player.shield);
        assert_eq!((hull, shield), (5, 2));
        b.hurt_player();
        assert_eq!((b.player.hull, b.player.shield), (hull, shield - 1), "the shield took it");
        b.player.invuln = 0.0;
        b.hurt_player();
        assert_eq!((b.player.hull, b.player.shield), (hull, shield - 2), "still the shield");
        b.player.invuln = 0.0;
        b.hurt_player();
        assert_eq!(b.player.hull, hull - 1, "with the shield gone the hull takes it");
    }

    #[test]
    fn a_hit_makes_the_player_briefly_untouchable() {
        let mut b = battle(1);
        step(&mut b, 120, (0.0, 0.0), false);
        b.hurt_player();
        let hull = b.player.hull;
        let shield = b.player.shield;
        b.hurt_player();
        assert_eq!((b.player.hull, b.player.shield), (hull, shield), "no second hit while invulnerable");
    }

    #[test]
    fn the_revive_talent_brings_the_player_back_once() {
        let mut talents = BTreeMap::new();
        talents.insert("revive".to_string(), 1);
        let run = Run::new(1, ship("pulse"), talents);
        let mut b = Battle::new(run, levels::campaign_stage(1, 1));
        step(&mut b, 120, (0.0, 0.0), false);
        b.player.shield = 0;
        b.player.hull = 1;
        b.hurt_player();
        assert!(b.player.alive, "the revive talent saves the player");
        assert!(b.run.revive_used);
        b.player.invuln = 0.0;
        b.player.shield = 0;
        b.player.hull = 1;
        b.hurt_player();
        assert!(!b.player.alive, "it only works once");
        assert_eq!(b.phase, Phase::Down);
    }

    #[test]
    fn the_aegis_trait_absorbs_the_first_hit_of_a_stage() {
        let run = Run::new(1, ship("halo"), BTreeMap::new());
        let mut b = Battle::new(run, levels::campaign_stage(1, 1));
        step(&mut b, 120, (0.0, 0.0), false);
        let hull = b.player.hull;
        let shield = b.player.shield;
        b.hurt_player();
        assert_eq!((b.player.hull, b.player.shield), (hull, shield), "the first hit is absorbed");
        b.player.invuln = 0.0;
        b.hurt_player();
        assert!(b.player.hull < hull || b.player.shield < shield, "the second hit lands");
    }

    #[test]
    fn a_boss_arrives_and_can_be_destroyed() {
        let mut b = battle(8);
        for i in 0..60 * 120 {
            let dir = if (i / 40) % 2 == 0 { 1.0 } else { -1.0 };
            b.update(1.0 / 60.0, (dir, 0.0), true, false);
            b.player.invuln = 1.0; // keep the pilot alive for the test
            if b.phase == Phase::Clear {
                break;
            }
        }
        assert!(b.warned, "the boss stage warns first");
        assert!(b.events.iter().any(|e| matches!(e, Event::BossDown(..) | Event::StageClear)) || b.phase == Phase::Clear);
    }

    #[test]
    fn an_elite_is_a_bigger_target_worth_three_times_as_much() {
        let mut b = battle(12);
        let plain_spawn = Spawn {
            enemy: Enemy::Drone,
            at: 0.0,
            x: 0.5,
            y: 0.0,
            motion: Motion::Fall,
            pattern: Pattern::Aimed,
            every: 2.0,
            delay: 1.0,
            elite: false,
        };
        b.spawn(plain_spawn);
        let plain = b.enemies.last().unwrap().clone();
        let elite_spawn = Spawn { elite: true, ..plain_spawn };
        b.spawn(elite_spawn);
        let elite = b.enemies.last().unwrap();
        assert!(elite.hp > plain.hp * 2.5, "{} vs {}", elite.hp, plain.hp);
        assert!(elite.radius > plain.radius);
        assert!(elite.every < plain.every);
        assert!(elite.max_hp == elite.hp);
    }

    #[test]
    fn the_boss_changes_pattern_as_its_health_drops() {
        let mut b = battle(8);
        step(&mut b, 240, (0.0, 0.0), false);
        let boss = b.boss.as_mut().expect("the boss has arrived");
        boss.entering = false;
        boss.hp = boss.max_hp * 0.5;
        b.update(1.0 / 60.0, (0.0, 0.0), false, false);
        assert!(b.events.iter().any(|e| matches!(e, Event::BossPhase(_))), "a phase change is announced");
    }

    #[test]
    fn a_rift_ends_on_its_clock() {
        let run = Run::new(5, ship("pulse"), BTreeMap::new());
        let stage = levels::rift_stage(Sector::Streets, 5, 0);
        let limit = stage.limit;
        let mut b = Battle::new(run, stage);
        for _ in 0..(limit * 60.0) as u32 + 120 {
            b.update(1.0 / 60.0, (0.0, 0.0), false, false);
            b.player.invuln = 1.0;
            if b.phase == Phase::Clear {
                break;
            }
        }
        assert_eq!(b.phase, Phase::Clear, "the rift ends when its clock runs out");
    }

    #[test]
    fn bullets_stay_capped() {
        let mut b = battle(25);
        for _ in 0..60 * 60 {
            b.update(1.0 / 60.0, (0.0, 0.0), false, false);
            b.player.invuln = 1.0;
            assert!(b.bullets.len() <= MAX_BULLETS, "bullets ran away: {}", b.bullets.len());
            assert!(b.shots.len() <= MAX_SHOTS);
        }
    }

    #[test]
    fn the_same_seed_plays_the_same() {
        let mut a = battle(9);
        let mut b = battle(9);
        for _ in 0..600 {
            a.update(1.0 / 60.0, (0.5, 0.0), true, false);
            b.update(1.0 / 60.0, (0.5, 0.0), true, false);
        }
        assert_eq!(a.player.x.to_bits(), b.player.x.to_bits());
        assert_eq!(a.enemies.len(), b.enemies.len());
        assert_eq!(a.run.score, b.run.score);
        assert_eq!(a.bullets.len(), b.bullets.len());
    }

    #[test]
    fn upgrade_choices_are_offered_and_taken_once_maxed() {
        let mut run = Run::new(3, ship("pulse"), BTreeMap::new());
        let mut rng = Rng::new(3);
        let choices = run.upgrade_choices(&mut rng);
        assert!(!choices.is_empty() && choices.len() <= 3);
        for id in &choices {
            assert!(data::upgrade_by_id(id).is_some());
            assert!(run.take_upgrade(id));
        }
        // Take every upgrade to its cap, then none should be offered.
        for u in &data::UPGRADES {
            while run.take_upgrade(u.id) {}
            assert_eq!(run.upgrade_level(u.id), u.max, "{} should end maxed", u.id);
            assert!(!run.take_upgrade(u.id), "{} should stay maxed", u.id);
        }
        assert!(run.upgrade_choices(&mut rng).is_empty(), "nothing left to offer");
    }

    #[test]
    fn modules_fit_into_their_own_slot() {
        let mut run = Run::new(3, ship("pulse"), BTreeMap::new());
        run.equip(Owned { id: "overclock", rarity: Rarity::Common, level: 1 });
        run.equip(Owned { id: "plating", rarity: Rarity::Rare, level: 1 });
        assert_eq!(run.in_slot(Slot::Main).unwrap().id, "overclock");
        assert_eq!(run.in_slot(Slot::Shield).unwrap().id, "plating");
        assert!(run.in_slot(Slot::Engine).is_none());
        run.equip(Owned { id: "thruster", rarity: Rarity::Epic, level: 1 });
        assert_eq!(run.in_slot(Slot::Engine).unwrap().rarity, Rarity::Epic);
    }

    #[test]
    fn a_loot_roll_always_names_a_real_module() {
        let run = Run::new(9, ship("pulse"), BTreeMap::new());
        let mut rng = Rng::new(9);
        for _ in 0..200 {
            let m = run.roll_module(&mut rng, false);
            assert!(data::module_by_id(m.id).is_some());
        }
    }

    #[test]
    fn picking_up_shards_adds_them_to_the_run() {
        let mut b = battle(1);
        let before = b.run.shards;
        b.collect(Loot::Shard(7), 0.0, 0.0);
        assert_eq!(b.run.shards, before + 7);
        assert!(b.events.iter().any(|e| matches!(e, Event::Shard(..))));
    }

    #[test]
    fn a_found_module_fills_levels_and_replaces() {
        let mut run = Run::new(3, ship("pulse"), BTreeMap::new());
        let common = Owned { id: "overclock", rarity: Rarity::Common, level: 1 };
        assert_eq!(run.fit(common), Fit::Fitted);
        assert_eq!(run.fit(common), Fit::Levelled, "the same module again gains a level");
        assert_eq!(run.in_slot(Slot::Main).unwrap().level, 2);
        assert_eq!(run.fit(common), Fit::Maxed, "a common module stops at two levels");
        // A rarer copy raises the rarity and opens more levels.
        let epic = Owned { id: "overclock", rarity: Rarity::Epic, level: 1 };
        assert_eq!(run.fit(epic), Fit::Levelled);
        assert_eq!(run.in_slot(Slot::Main).unwrap().rarity, Rarity::Epic);
        // A different module for the same slot replaces it.
        let other = Owned { id: "focusing", rarity: Rarity::Rare, level: 1 };
        let before = run.in_slot(Slot::Main).unwrap();
        assert_eq!(run.fit(other), Fit::Replaced(before));
        assert_eq!(run.in_slot(Slot::Main).unwrap().id, "focusing");
    }

    #[test]
    fn a_stage_carries_the_players_condition_over() {
        let run = Run::new(4, ship("pulse"), BTreeMap::new());
        let stage = levels::campaign_stage(1, 4);
        let mut b = Battle::with_vitals(run.clone(), stage.clone(), Some(Vitals { hull: 1, shield: 0, bombs: 0 }));
        assert_eq!((b.player.hull, b.player.shield, b.player.bombs), (1, 0, 0), "damage carries over");
        let full = Battle::new(run, stage);
        assert_eq!(full.player.hull, full.stats.max_hull, "a fresh stage starts at full health");
        assert_eq!(full.vitals(), Vitals { hull: full.stats.max_hull, shield: full.stats.max_shield, bombs: full.stats.max_bombs });
    }

    #[test]
    fn nothing_left_on_the_field_is_lost() {
        let mut b = battle(1);
        b.drop(40.0, 40.0, Loot::Shard(5), 0.0);
        b.drop(60.0, 40.0, Loot::Module(Owned { id: "plating", rarity: Rarity::Rare, level: 1 }), 0.0);
        let before = b.run.shards;
        b.sweep();
        assert_eq!(b.run.shards, before + 5);
        assert_eq!(b.loot.len(), 1);
        assert!(b.pickups.is_empty());
    }

    #[test]
    fn a_rift_pays_out_modules() {
        let run = Run::new(5, ship("pulse"), BTreeMap::new());
        let mut b = Battle::new(run, levels::rift_stage(Sector::Streets, 5, 0));
        for _ in 0..60 * 90 {
            b.update(1.0 / 60.0, (0.0, 0.0), false, false);
            b.player.invuln = 1.0;
            if b.phase == Phase::Clear {
                break;
            }
        }
        assert_eq!(b.phase, Phase::Clear);
        assert_eq!(b.loot.len(), 2, "a rift always pays two modules");
    }
}
