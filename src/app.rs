//! The game's state machine: which screen is showing, what the buttons do
//! on it, and how a run moves from stage to stage. Drawing lives in
//! `screens`; this file only decides what happens.

use crate::art::{self, Backdrop};
use crate::audio::{Audio, Sfx, Track};
use crate::data::{self, Owned};
use crate::fx::Fx;
use crate::game::{Battle, Event, Fit, Mode, Phase, Run, SideKind};
use crate::gfx::{self, rgb};
use crate::input::{Controls, Pad};
use crate::levels::{self, Kind, Sector};
use crate::rng::Rng;
use crate::save::Save;
use crate::text::{self, Lang, Text};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    /// The opening cutscene.
    Cutscene,
    Title,
    /// Fighters and talents.
    Hangar,
    /// The sector map, where a run is launched.
    Map,
    Battle,
    /// Three upgrades to pick from after a stage.
    Upgrade,
    /// A module that dropped, to fit or to leave.
    Loot,
    /// The end of a run.
    Result,
    /// Post-game mode picker: boss rush, daily seed, abyss, ascension.
    Challenge,
    /// The in-run codex of everything discovered.
    Codex,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Victory,
    Defeat,
    Retreat,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TitleItem {
    Continue,
    Start,
    Hangar,
    Endless,
    /// Post-game challenges and the codex, once the Core has been broken.
    Challenge,
    Settings,
}

impl TitleItem {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            TitleItem::Continue => text::CONTINUE.get(lang),
            TitleItem::Start => text::START.get(lang),
            TitleItem::Hangar => text::HANGAR.get(lang),
            TitleItem::Endless => text::ENDLESS.get(lang),
            TitleItem::Challenge => text::CHALLENGE.get(lang),
            TitleItem::Settings => text::SETTINGS.get(lang),
        }
    }

    pub fn accent(self) -> u32 {
        match self {
            TitleItem::Continue => art::GREEN,
            TitleItem::Start => art::CYAN,
            TitleItem::Hangar => art::MAGENTA,
            TitleItem::Endless => art::ORANGE,
            TitleItem::Challenge => art::YELLOW,
            TitleItem::Settings => art::DIM,
        }
    }
}

/// One row in the post-game challenge picker.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChallengeItem {
    BossRush,
    Daily,
    Abyss,
    Ascension,
    Codex,
    Back,
}

impl ChallengeItem {
    pub const ALL: [ChallengeItem; 6] = [
        ChallengeItem::BossRush,
        ChallengeItem::Daily,
        ChallengeItem::Abyss,
        ChallengeItem::Ascension,
        ChallengeItem::Codex,
        ChallengeItem::Back,
    ];

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            ChallengeItem::BossRush => text::BOSS_RUSH.get(lang),
            ChallengeItem::Daily => text::DAILY.get(lang),
            ChallengeItem::Abyss => text::ABYSS.get(lang),
            ChallengeItem::Ascension => text::ASCENSION.get(lang),
            ChallengeItem::Codex => text::CODEX.get(lang),
            ChallengeItem::Back => text::BACK.get(lang),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsItem {
    Language,
    Music,
    Sfx,
    Shake,
    Quality,
    Reset,
    Back,
}

impl SettingsItem {
    pub const ALL: [SettingsItem; 7] = [
        SettingsItem::Language,
        SettingsItem::Music,
        SettingsItem::Sfx,
        SettingsItem::Shake,
        SettingsItem::Quality,
        SettingsItem::Reset,
        SettingsItem::Back,
    ];
}

/// How a run ended, and what it earned.
pub struct Result {
    pub outcome: Outcome,
    pub score: u32,
    pub shards: u32,
    pub stage: u32,
    pub wave: u32,
    pub kills: u32,
    pub time: f32,
    pub new_best: bool,
    pub unlocked: Vec<&'static str>,
}

/// How long each line of the cutscene stays up.
const CUT_LINE: f32 = 4.2;
/// Seconds the wreck stays on screen before the result appears.
const DOWN_TIME: f32 = 1.9;

pub struct App {
    pub save: Save,
    pub lang: Lang,
    pub screen: Screen,
    /// Seconds since the game started, for animation.
    pub time: f32,
    pub backdrop: Backdrop,
    pub fx: Fx,
    pub audio: Audio,
    /// The stage being fought, if any.
    pub battle: Option<Battle>,
    /// The run in progress, if any.
    pub run: Option<Run>,
    pub paused: bool,
    /// Which row or button has the focus on the current screen.
    pub cursor: usize,
    /// Seconds into the cutscene.
    pub cut: f32,
    /// The upgrades on offer.
    pub choices: Vec<&'static str>,
    /// Modules waiting for a decision.
    pub loot: Vec<Owned>,
    /// What the last decision did, shown on the loot screen.
    pub last_fit: Option<Fit>,
    pub result: Option<Result>,
    /// A short message for the player, and how long it has left.
    pub note: Option<(String, f32)>,
    /// Waiting for the player to confirm erasing the save.
    pub confirm_reset: bool,
    /// The next stage is a rift room rather than a campaign stage.
    pub rift: bool,
    /// Fighters unlocked by a boss during this run.
    pub unlocked: Vec<&'static str>,
    /// Which fighter the hangar is showing.
    pub hangar_ship: usize,
    /// How long the player has been down.
    pub down_time: f32,
    /// The seed every stage of this run is built from.
    pub seed: u64,
    /// The drawing budget in use, when the player leaves it to the game.
    auto_level: u8,
    /// Seconds and frames since the budget was last looked at.
    probe: f32,
    probe_frames: u32,
    /// How many windows in a row were too slow, or comfortably fast.
    slow_windows: u32,
    fast_windows: u32,
    /// The frame rate last measured, for the settings screen.
    pub fps: f32,
}

impl App {
    pub fn new(save: Save, audio: Audio) -> App {
        let lang = save.language();
        let save_quality = save.quality;
        let mut fx = Fx::default();
        fx.shake_enabled = save.shake;
        let mut app = App {
            // The opening plays at every launch. `seen_intro` is still written
            // to the save, but it no longer decides whether a player gets the
            // story: a handheld is picked up and put down, and the animation is
            // part of starting the game, not a one-off.
            screen: Screen::Cutscene,
            save,
            lang,
            time: 0.0,
            backdrop: Backdrop::new(),
            fx,
            audio,
            battle: None,
            run: None,
            paused: false,
            cursor: 0,
            cut: 0.0,
            choices: Vec::new(),
            loot: Vec::new(),
            last_fit: None,
            result: None,
            note: None,
            confirm_reset: false,
            rift: false,
            unlocked: Vec::new(),
            hangar_ship: 0,
            down_time: 0.0,
            seed: 0x5EED_1234_ABCD_0001,
            auto_level: match save_quality {
                1 => gfx::HIGH,
                2 => gfx::MEDIUM,
                3 => gfx::LOW,
                // Everything drawn, on every machine. The game is made
                // cheap enough to hold that on a handheld; a player who
                // wants a lighter picture can pick a lower budget in the
                // settings, and "auto" is one of the choices there.
                _ => gfx::HIGH,
            },
            probe: 0.0,
            probe_frames: 0,
            slow_windows: 0,
            fast_windows: 0,
            fps: 0.0,
        };
        gfx::set_quality(app.auto_level);
        app.audio.music_volume = app.save.music;
        app.audio.sfx_volume = app.save.sfx;
        app.hangar_ship = data::SHIPS.iter().position(|s| s.id == app.save.ship).unwrap_or(0);
        app.audio.music(Track::Menu);
        app
    }

    /// The sector the backdrop is tinted for.
    pub fn sector(&self) -> Sector {
        if let Some(b) = &self.battle {
            return b.stage.sector;
        }
        if let Some(r) = &self.run {
            return Sector::of(r.stage.max(1));
        }
        Sector::of(self.next_stage())
    }

    /// The stage a campaign run would start at: the checkpoint's sector.
    pub fn next_stage(&self) -> u32 {
        match self.save.checkpoint {
            0 => 1,
            s => (s * levels::SECTOR_LEN + 1).min(levels::FINAL_STAGE),
        }
    }

    pub fn title_items(&self) -> Vec<TitleItem> {
        let mut items = Vec::new();
        if self.save.checkpoint > 0 {
            items.push(TitleItem::Continue);
        }
        items.push(TitleItem::Start);
        items.push(TitleItem::Hangar);
        // Always open. Endless used to appear only after the core was broken,
        // which meant a player who never finished the campaign never saw it.
        items.push(TitleItem::Endless);
        if self.save.core_broken {
            items.push(TitleItem::Challenge);
        }
        items.push(TitleItem::Settings);
        items
    }

    pub fn say(&mut self, text: Text) {
        self.note = Some((text.get(self.lang).to_string(), 2.4));
    }

    pub fn go(&mut self, screen: Screen) {
        self.screen = screen;
        self.cursor = 0;
        self.confirm_reset = false;
        if screen != Screen::Battle {
            self.audio.music(Track::Menu);
        }
    }

    // ---- The frame ------------------------------------------------------

    /// Chooses how much the frame may draw. A window of frames that costs
    /// too much steps the budget down for good; a long stretch that is
    /// comfortable lets it climb back, never past the point that stuttered.
    pub fn watch_frame(&mut self, dt: f32) {
        self.probe += dt;
        self.probe_frames += 1;
        if self.probe < 0.5 {
            return;
        }
        let each = self.probe / self.probe_frames as f32;
        self.probe = 0.0;
        self.probe_frames = 0;
        self.fps = if each > 0.0 { 1.0 / each } else { 0.0 };
        // The player's own choice wins over all of this.
        if self.save.quality != 0 {
            let level = (self.save.quality - 1).min(gfx::LOW);
            if level != self.auto_level {
                self.auto_level = level;
                gfx::set_quality(level);
            }
            return;
        }
        // A device that cannot hold the top budget gives up the expensive
        // sparkle, never the picture: the glow, the stars and the grid are
        // what the game looks like, so the floor stops at medium.
        let floor = gfx::MEDIUM;
        if each > 0.021 {
            self.slow_windows += 1;
            self.fast_windows = 0;
            if self.slow_windows >= 3 && self.auto_level < floor {
                self.auto_level += 1;
                self.slow_windows = 0;
                gfx::set_quality(self.auto_level);
            }
        } else if each < 0.0175 {
            self.fast_windows += 1;
            self.slow_windows = 0;
            if self.fast_windows >= 8 && self.auto_level > gfx::HIGH {
                self.auto_level -= 1;
                self.fast_windows = 0;
                gfx::set_quality(self.auto_level);
            }
        } else {
            self.slow_windows = 0;
            self.fast_windows = 0;
        }
    }

    pub fn update(&mut self, dt: f32, c: &Controls) {
        self.time += dt;
        self.fx.update(dt);
        self.audio.update(dt);
        self.audio.music_volume = self.save.music;
        self.audio.sfx_volume = self.save.sfx;
        self.fx.shake_enabled = self.save.shake;
        if let Some((_, left)) = self.note.as_mut() {
            *left -= dt;
            if *left <= 0.0 {
                self.note = None;
            }
        }
        let speed = if self.screen == Screen::Battle { 90.0 } else { 26.0 };
        self.backdrop.update(dt, speed);
        match self.screen {
            Screen::Cutscene => self.update_cutscene(dt, c),
            Screen::Title => self.update_title(c),
            Screen::Hangar => self.update_hangar(c),
            Screen::Map => self.update_map(c),
            Screen::Battle => self.update_battle(dt, c),
            Screen::Upgrade => self.update_upgrade(c),
            Screen::Loot => self.update_loot(c),
            Screen::Result => self.update_result(c),
            Screen::Challenge => self.update_challenge(c),
            Screen::Codex => self.update_codex(c),
            Screen::Settings => self.update_settings(c),
        }
    }

    // ---- Cutscene -------------------------------------------------------

    fn update_cutscene(&mut self, dt: f32, c: &Controls) {
        self.cut += dt;
        let end = CUT_LINE * 3.0;
        if self.cut >= end || c.pressed(Pad::A) || c.pressed(Pad::Start) || c.pressed(Pad::B) {
            self.save.seen_intro = true;
            self.save.store();
            self.audio.play(Sfx::UiOk);
            self.go(Screen::Title);
        }
    }

    // ---- Title ----------------------------------------------------------

    fn update_title(&mut self, c: &Controls) {
        let items = self.title_items();
        let n = items.len();
        if n == 0 {
            return;
        }
        if c.nav(Pad::Up) {
            self.cursor = (self.cursor + n - 1) % n;
            self.audio.play(Sfx::UiMove);
        }
        if c.nav(Pad::Down) {
            self.cursor = (self.cursor + 1) % n;
            self.audio.play(Sfx::UiMove);
        }
        if c.pressed(Pad::A) {
            self.audio.play(Sfx::UiOk);
            match items[self.cursor.min(n - 1)] {
                TitleItem::Continue => {
                    self.start_run(Mode::Campaign, self.next_stage());
                }
                TitleItem::Start => self.start_run(Mode::Campaign, 1),
                TitleItem::Hangar => self.go(Screen::Hangar),
                TitleItem::Endless => self.start_run(Mode::Endless, 1),
                TitleItem::Challenge => self.go(Screen::Challenge),
                TitleItem::Settings => self.go(Screen::Settings),
            }
        }
    }

    // ---- Challenge picker ----------------------------------------------

    fn update_challenge(&mut self, c: &Controls) {
        let n = ChallengeItem::ALL.len();
        if c.nav(Pad::Up) {
            self.cursor = (self.cursor + n - 1) % n;
            self.audio.play(Sfx::UiMove);
        }
        if c.nav(Pad::Down) {
            self.cursor = (self.cursor + 1) % n;
            self.audio.play(Sfx::UiMove);
        }
        // Left/right on the ascension row sets the difficulty tier.
        if self.cursor == 3 {
            let step = if c.nav(Pad::Right) { 1 } else if c.nav(Pad::Left) { -1 } else { 0 };
            if step != 0 {
                self.save.ascension = (self.save.ascension as i32 + step).clamp(0, 8) as u32;
                self.save.store();
                self.audio.play(Sfx::UiMove);
            }
        }
        if c.pressed(Pad::A) {
            match ChallengeItem::ALL[self.cursor.min(n - 1)] {
                ChallengeItem::BossRush => {
                    self.audio.play(Sfx::UiOk);
                    self.start_run(Mode::BossRush, 1);
                }
                ChallengeItem::Daily => {
                    self.audio.play(Sfx::UiOk);
                    self.start_run(Mode::Daily, 1);
                }
                ChallengeItem::Abyss => {
                    self.audio.play(Sfx::UiOk);
                    self.start_run(Mode::Abyss, 1);
                }
                ChallengeItem::Ascension => {
                    self.audio.play(Sfx::UiOk);
                    self.start_run(Mode::Campaign, 1);
                }
                ChallengeItem::Codex => {
                    self.audio.play(Sfx::UiOk);
                    self.go(Screen::Codex);
                }
                ChallengeItem::Back => {
                    self.audio.play(Sfx::UiBack);
                    self.go(Screen::Title);
                }
            }
        }
        if c.pressed(Pad::B) {
            self.audio.play(Sfx::UiBack);
            self.go(Screen::Title);
        }
    }

    // ---- Codex ---------------------------------------------------------

    fn update_codex(&mut self, c: &Controls) {
        if c.nav(Pad::Left) || c.nav(Pad::Right) || c.nav(Pad::Up) || c.nav(Pad::Down) {
            self.cursor = (self.cursor + 1) % 3;
            self.audio.play(Sfx::UiMove);
        }
        if c.pressed(Pad::A) || c.pressed(Pad::B) {
            self.audio.play(Sfx::UiBack);
            self.go(Screen::Challenge);
        }
    }

    // ---- Hangar ---------------------------------------------------------

    fn update_hangar(&mut self, c: &Controls) {
        let rows = data::TALENTS.len() + 1;
        if c.nav(Pad::Up) {
            self.cursor = (self.cursor + rows - 1) % rows;
            self.audio.play(Sfx::UiMove);
        }
        if c.nav(Pad::Down) {
            self.cursor = (self.cursor + 1) % rows;
            self.audio.play(Sfx::UiMove);
        }
        if self.cursor == 0 {
            if c.nav(Pad::Left) {
                self.hangar_ship = (self.hangar_ship + data::SHIPS.len() - 1) % data::SHIPS.len();
                self.audio.play(Sfx::UiMove);
            }
            if c.nav(Pad::Right) {
                self.hangar_ship = (self.hangar_ship + 1) % data::SHIPS.len();
                self.audio.play(Sfx::UiMove);
            }
            if c.pressed(Pad::A) {
                let ship = &data::SHIPS[self.hangar_ship];
                if self.save.owns(ship.id) {
                    self.save.ship = ship.id.to_string();
                    self.save.store();
                    self.audio.play(Sfx::UiOk);
                } else if ship.price > 0 && self.save.buy_ship(ship.id) {
                    self.save.ship = ship.id.to_string();
                    self.save.store();
                    self.audio.play(Sfx::Upgrade);
                } else {
                    self.audio.play(Sfx::UiError);
                    self.say(if ship.price > 0 { text::NOT_ENOUGH } else { text::SHIP_LOCKED });
                }
            }
        } else if c.pressed(Pad::A) {
            let talent = &data::TALENTS[self.cursor - 1];
            let level = self.save.talent_level(talent.id);
            if self.save.buy_talent(talent.id) {
                self.save.store();
                self.audio.play(Sfx::Upgrade);
            } else {
                self.audio.play(Sfx::UiError);
                self.say(if level >= talent.max { text::MAXED } else { text::NOT_ENOUGH });
            }
        }
        if c.pressed(Pad::B) {
            self.audio.play(Sfx::UiBack);
            self.go(Screen::Title);
        }
    }

    // ---- Map ------------------------------------------------------------

    fn update_map(&mut self, c: &Controls) {
        if c.nav(Pad::Up) || c.nav(Pad::Down) || c.nav(Pad::Left) || c.nav(Pad::Right) {
            self.cursor = 1 - self.cursor.min(1);
            self.audio.play(Sfx::UiMove);
        }
        if c.pressed(Pad::A) {
            let rift = self.cursor == 1;
            let stage = self.next_stage();
            self.rift = rift;
            if rift {
                self.audio.play(Sfx::RiftEnter);
            }
            self.start_run(Mode::Campaign, stage);
        }
        if c.pressed(Pad::B) {
            self.audio.play(Sfx::UiBack);
            self.go(Screen::Title);
        }
    }

    // ---- A run ----------------------------------------------------------

    /// Unlocks every codex page at once, the reward for breaking the Core.
    fn discover_all(&mut self) {
        for i in 0..32 {
            self.save.discover(i);
        }
        self.save.store();
    }

    /// Starts a run at `stage` in the given mode.
    fn start_run(&mut self, mode: Mode, stage: u32) {
        let ship = self.save.flying();
        // Flying a fighter enters it in the codex.
        if let Some(pos) = data::SHIPS.iter().position(|s| s.id == ship.id) {
            self.save.discover(16 + pos as u32);
        }
        // A daily run takes its seed from today's date; ascension runs carry
        // the difficulty tier chosen in the challenge picker.
        let seed = if mode == Mode::Daily {
            self.daily_seed()
        } else {
            self.seed
        };
        let mut run = Run::new(seed, ship, self.save.talents.clone());
        run.mode = mode;
        run.endless = mode == Mode::Endless;
        run.ascension = if mode == Mode::Campaign { self.save.ascension } else { 0 };
        if run.endless {
            run.wave = 1;
        } else {
            run.stage = stage.clamp(1, levels::FINAL_STAGE);
        }
        self.run = Some(run);
        self.battle = None;
        self.loot.clear();
        self.choices.clear();
        self.unlocked.clear();
        self.start_stage();
    }

    /// The local calendar date, packed into a seed. Uses libc-free arithmetic
    /// on the Unix day count so the handheld needs no time libraries.
    fn daily_seed(&self) -> u64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let days = secs / 86400;
        // Convert the day count into a civil date by the standard algorithm.
        let z = days as i64 + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = mp + if mp < 10 { 3 } else { -9 };
        let year = (y + if m <= 2 { 1 } else { 0 }) as u32;
        levels::daily_seed(year, m as u32, d as u32)
    }

    /// Builds the next stage and puts the player into it.
    fn start_stage(&mut self) {
        let Some(run) = self.run.as_ref() else { return };
        let stage = match run.mode {
            Mode::Endless => levels::endless_wave(run.wave, run.seed),
            Mode::BossRush => {
                if run.stage > 4 {
                    levels::boss_rush_stage(0, run.seed)
                } else {
                    levels::boss_rush_stage(run.stage - 1, run.seed)
                }
            }
            Mode::Abyss => levels::abyss_stage(run.stage - 1, run.seed),
            Mode::Daily => levels::campaign_stage(run.stage, run.seed),
            Mode::Campaign if self.rift => {
                levels::rift_stage(Sector::of(run.stage), run.seed, Sector::of(run.stage).number() - 1)
            }
            Mode::Campaign => levels::campaign_stage(run.stage, run.seed),
        };
        let carry = self.battle.as_ref().map(|b| b.vitals());
        let battle = Battle::with_vitals(run.clone(), stage, carry);
        self.battle = Some(battle);
        self.fx.clear();
        self.paused = false;
        self.down_time = 0.0;
        self.screen = Screen::Battle;
        self.audio.play(Sfx::Launch);
        self.music_for_stage();
    }

    fn music_for_stage(&mut self) {
        let Some(b) = self.battle.as_ref() else { return };
        let track = if b.run.endless {
            Track::Endless
        } else if matches!(b.stage.kind, Kind::Boss | Kind::Final) {
            Track::Boss
        } else {
            Track::Battle(b.stage.sector as u32)
        };
        self.audio.music(track);
    }

    fn update_battle(&mut self, dt: f32, c: &Controls) {
        if c.pressed(Pad::Start) {
            self.paused = !self.paused;
            self.cursor = 0;
            self.audio.play(Sfx::UiMove);
        }
        if self.paused {
            if c.nav(Pad::Up) || c.nav(Pad::Down) {
                self.cursor = 1 - self.cursor.min(1);
                self.audio.play(Sfx::UiMove);
            }
            if c.pressed(Pad::B) {
                self.paused = false;
                self.audio.play(Sfx::UiBack);
            } else if c.pressed(Pad::A) {
                if self.cursor == 0 {
                    self.paused = false;
                    self.audio.play(Sfx::UiOk);
                } else {
                    self.audio.play(Sfx::UiBack);
                    self.end_run(Outcome::Retreat);
                }
            }
            return;
        }

        let finished = {
            let Some(b) = self.battle.as_mut() else { return };
            b.update(dt, c.movement(), c.down(Pad::A), c.pressed(Pad::B));
            b.finished()
        };
        self.react();

        let down = self.battle.as_ref().is_some_and(|b| b.phase == Phase::Down);
        if down {
            self.down_time += dt;
            if self.down_time >= DOWN_TIME {
                self.end_run(Outcome::Defeat);
            }
            return;
        }
        if finished {
            self.finish_stage();
        }
    }

    /// Turns what happened in the battle into sparks, shake and sound.
    fn react(&mut self) {
        let (events, px, py, ship_color) = {
            let Some(b) = self.battle.as_mut() else { return };
            (std::mem::take(&mut b.events), b.player.x, b.player.y, b.run.ship.color)
        };
        for e in events {
            match e {
                Event::Fired(g) => self.audio.play(Sfx::Gun(g)),
                Event::SideFired(k) => self.audio.play(match k {
                    SideKind::Wingman => Sfx::SideWingman,
                    SideKind::Mine => Sfx::SideMine,
                    SideKind::Missile => Sfx::SideMissile,
                    SideKind::Drone => Sfx::SideDrone,
                    SideKind::Pulse => Sfx::SidePulse,
                }),
                Event::EnemyFired(p, x, y) => {
                    self.audio.play(Sfx::Pattern(p));
                    self.fx.spark(x, y, rgb(art::MAGENTA), 3, 40.0);
                }
                Event::Hit(x, y) => {
                    self.audio.play(Sfx::Hit);
                    self.fx.spark(x, y, rgb(art::CYAN), 4, 70.0);
                }
                Event::Crit(x, y) => {
                    self.audio.play(Sfx::Crit);
                    self.fx.streaks(x, y, rgb(art::YELLOW), 6, 120.0);
                    self.fx.floater(x, y - 8.0, "CRIT", rgb(art::YELLOW), 11.0);
                }
                Event::Killed(k, x, y) => {
                    self.audio.play(Sfx::Kill(k));
                    if !self.save.discovered(k.index()) {
                        self.save.discover(k.index());
                    }
                    let c = rgb(art::enemy_color(k));
                    self.fx.spark(x, y, c, 14, 150.0);
                    self.fx.debris(x, y, c, 6, 90.0);
                    self.fx.shock(x, y, k.radius() * 2.4, c, 0.35);
                }
                Event::BossPhase(_) => {
                    self.audio.play(Sfx::BossPhase);
                    self.fx.shake(5.0, 0.5);
                    self.fx.flash_now(rgb(art::RED), 0.5);
                }
                Event::BossDown(x, y) => {
                    self.audio.play(Sfx::BossDown);
                    self.fx.shake(9.0, 1.0);
                    self.fx.flash_now(rgb(0xFFFFFF), 1.0);
                    self.fx.spark(x, y, rgb(art::YELLOW), 40, 260.0);
                    self.fx.debris(x, y, rgb(art::MAGENTA), 24, 180.0);
                    self.fx.shock(x, y, 180.0, rgb(art::MAGENTA), 0.9);
                }
                Event::ShieldHit => {
                    self.audio.play(Sfx::ShieldHit);
                    self.fx.shock(px, py, 34.0, rgb(art::CYAN), 0.3);
                    self.fx.shake(3.0, 0.25);
                }
                Event::ShieldBreak => {
                    self.audio.play(Sfx::ShieldBreak);
                    self.fx.streaks(px, py, rgb(art::CYAN), 16, 200.0);
                    self.fx.shake(5.0, 0.35);
                }
                Event::HullHit => {
                    self.audio.play(Sfx::HullHit);
                    self.fx.spark(px, py, rgb(art::RED), 16, 160.0);
                    self.fx.debris(px, py, rgb(ship_color), 6, 110.0);
                    self.fx.shake(6.0, 0.4);
                    self.fx.flash_now(rgb(art::RED), 0.35);
                }
                Event::Down => {
                    self.audio.play(Sfx::Down);
                    self.fx.spark(px, py, rgb(ship_color), 40, 240.0);
                    self.fx.debris(px, py, rgb(ship_color), 20, 170.0);
                    self.fx.shock(px, py, 140.0, rgb(art::ORANGE), 0.8);
                    self.fx.shake(10.0, 0.9);
                }
                Event::Revived => {
                    self.audio.play(Sfx::Revived);
                    self.fx.shock(px, py, 160.0, rgb(art::GREEN), 0.7);
                    self.fx.flash_now(rgb(art::GREEN), 0.5);
                }
                Event::Bomb => {
                    self.audio.play(Sfx::Bomb);
                    self.fx.shock(px, py, 190.0, rgb(art::YELLOW), 0.6);
                    self.fx.flash_now(rgb(art::YELLOW), 0.6);
                    self.fx.shake(6.0, 0.4);
                }
                Event::Shard(x, y) => {
                    self.audio.play(Sfx::Shard);
                    self.fx.motes(x, y, rgb(art::CYAN), 3);
                }
                Event::Module(m, x, y) => {
                    self.audio.play(Sfx::Module(m.rarity));
                    self.fx.motes(x, y, art::rarity_color(m.rarity), 10);
                    self.fx.shock(x, y, 40.0, art::rarity_color(m.rarity), 0.4);
                }
                Event::Repair => {
                    self.audio.play(Sfx::Upgrade);
                    self.fx.motes(px, py, rgb(art::GREEN), 8);
                }
                Event::BombUp => {
                    self.audio.play(Sfx::Upgrade);
                    self.fx.motes(px, py, rgb(art::ORANGE), 8);
                }
                Event::Graze => {
                    self.audio.play(Sfx::Graze);
                    self.fx.spark(px, py, rgb(0xFFFFFF), 2, 60.0);
                }
                Event::Combo(n) => {
                    self.audio.play(Sfx::Combo);
                    self.fx.floater(px, py - 26.0, &format!("{n} COMBO"), rgb(art::YELLOW), 12.0);
                }
                Event::WaveIn => self.audio.play(Sfx::WaveIn),
                Event::StageClear => self.audio.play(Sfx::StageClear),
                Event::Warning => self.audio.play(Sfx::Warning),
                Event::TimeUp => self.audio.play(Sfx::TimeUp),
                Event::ComboLost => self.audio.play(Sfx::ComboLost),
            }
        }
    }

    /// The stage is over: bank what is on the field, move the run on, and
    /// either end the run or offer what was earned.
    fn finish_stage(&mut self) {
        let Some(mut battle) = self.battle.take() else { return };
        battle.sweep();
        let mut run = battle.run;
        let kind = battle.stage.kind;
        self.loot = std::mem::take(&mut battle.loot);
        self.last_fit = None;

        let mut victory = false;
        match run.mode {
            Mode::Endless => run.wave += 1,
            Mode::Daily => {
                // One fixed field a day: clearing it is the whole run.
                self.save.best_daily = self.save.best_daily.max(run.score);
                victory = true;
            }
            Mode::BossRush => {
                run.stage += 1;
                if run.stage > 4 {
                    self.save.best_rush = self.save.best_rush.max(run.score);
                    victory = true;
                }
            }
            Mode::Abyss => {
                run.stage += 1;
                if run.stage > 9 {
                    self.save.abyss_cleared = true;
                    victory = true;
                }
            }
            Mode::Campaign if self.rift => self.rift = false,
            Mode::Campaign => {
                self.save.cleared = self.save.cleared.max(run.stage);
                if matches!(kind, Kind::Boss | Kind::Final) {
                    let unlocked = self.save.clear_sector(Sector::of(run.stage).number());
                    if !unlocked.is_empty() {
                        self.unlocked = unlocked;
                    }
                    if kind == Kind::Final {
                        if !self.save.core_broken {
                            self.discover_all();
                        }
                        self.save.core_broken = true;
                        // Clearing the core at this ascension tier banks it.
                        if run.ascension >= self.save.ascension_cleared {
                            self.save.ascension_cleared = run.ascension;
                        }
                        victory = true;
                    }
                    self.save.store();
                    if self.save.failed {
                        self.say(text::SAVE_FAILED);
                    }
                }
                if !victory {
                    run.stage += 1;
                }
            }
        }
        self.run = Some(run);
        if victory {
            self.end_run(Outcome::Victory);
            return;
        }
        if !self.loot.is_empty() {
            self.cursor = 0;
            self.screen = Screen::Loot;
            return;
        }
        self.offer_upgrades();
    }

    fn offer_upgrades(&mut self) {
        let Some(run) = self.run.as_ref() else { return };
        let mut rng = Rng::for_stage(run.seed, 7000 + run.stage + run.wave);
        let choices = run.upgrade_choices(&mut rng);
        if choices.is_empty() {
            self.start_stage();
            return;
        }
        self.choices = choices;
        self.cursor = 0;
        self.screen = Screen::Upgrade;
    }

    fn update_upgrade(&mut self, c: &Controls) {
        let n = self.choices.len();
        if n == 0 {
            self.start_stage();
            return;
        }
        if c.nav(Pad::Left) || c.nav(Pad::Up) {
            self.cursor = (self.cursor + n - 1) % n;
            self.audio.play(Sfx::UiMove);
        }
        if c.nav(Pad::Right) || c.nav(Pad::Down) {
            self.cursor = (self.cursor + 1) % n;
            self.audio.play(Sfx::UiMove);
        }
        if c.pressed(Pad::A) {
            let id = self.choices[self.cursor.min(n - 1)];
            if let Some(run) = self.run.as_mut() {
                run.take_upgrade(id);
            }
            self.audio.play(Sfx::Upgrade);
            self.choices.clear();
            self.start_stage();
        }
    }

    fn update_loot(&mut self, c: &Controls) {
        let Some(found) = self.loot.first().copied() else {
            self.offer_upgrades();
            return;
        };
        if c.nav(Pad::Left) || c.nav(Pad::Right) || c.nav(Pad::Up) || c.nav(Pad::Down) {
            self.cursor = 1 - self.cursor.min(1);
            self.audio.play(Sfx::UiMove);
        }
        if c.pressed(Pad::A) || c.pressed(Pad::B) {
            let fit = if c.pressed(Pad::A) {
                let fit = self.run.as_mut().map(|r| r.fit(found)).unwrap_or(Fit::Maxed);
                self.audio.play(Sfx::Module(found.rarity));
                // If this module completed a set, tell the player: the bonus
                // is otherwise invisible until they notice the numbers.
                let woke = self.run.as_ref().map(|r| {
                    data::active_synergies(&r.modules)
                        .iter()
                        .find(|s| s.needs.contains(&found.id))
                        .map(|s| s.name.get(self.lang))
                }).flatten();
                if let Some(name) = woke {
                    self.say(text::SYNERGY_ON);
                    self.note = Some((format!("{} · {}", text::SYNERGY_ON.get(self.lang), name), 2.8));
                }
                fit
            } else {
                self.audio.play(Sfx::UiBack);
                Fit::Maxed
            };
            self.last_fit = Some(fit);
            self.loot.remove(0);
            self.cursor = 0;
            if self.loot.is_empty() {
                self.offer_upgrades();
            }
        }
    }

    fn end_run(&mut self, outcome: Outcome) {
        // While a stage is being played the battle owns the run, so take it
        // back first: a defeat or a retreat must still bank what the stage
        // earned, not what the run held when the stage began.
        if let Some(b) = self.battle.take() {
            self.run = Some(b.run);
        }
        let Some(run) = self.run.take() else { return };
        let best = self.save.best_score;
        let wave = if run.endless { run.wave } else { 0 };
        // Bank the mode-specific best even on a defeat: a hard-fought daily
        // or boss rush still counts for the player's record.
        match run.mode {
            Mode::Daily => self.save.best_daily = self.save.best_daily.max(run.score),
            Mode::BossRush => self.save.best_rush = self.save.best_rush.max(run.score),
            _ => {}
        }
        self.save.finish_run(run.score, run.shards, wave);
        self.save.playtime += run.time as u64;
        self.save.store();
        if self.save.failed {
            self.say(text::SAVE_FAILED);
        }
        self.result = Some(Result {
            outcome,
            score: run.score,
            shards: run.shards,
            stage: run.stage,
            wave: run.wave,
            kills: run.kills,
            time: run.time,
            new_best: run.score > best,
            unlocked: std::mem::take(&mut self.unlocked),
        });
        self.battle = None;
        self.loot.clear();
        self.choices.clear();
        self.paused = false;
        self.rift = false;
        self.fx.clear();
        self.screen = Screen::Result;
        self.audio.music(Track::Menu);
    }

    fn update_result(&mut self, c: &Controls) {
        if c.pressed(Pad::A) || c.pressed(Pad::B) || c.pressed(Pad::Start) {
            self.audio.play(Sfx::UiOk);
            self.go(Screen::Title);
        }
    }

    // ---- Settings -------------------------------------------------------

    fn update_settings(&mut self, c: &Controls) {
        let n = SettingsItem::ALL.len();
        if self.confirm_reset {
            if c.pressed(Pad::A) {
                self.save.reset_progress();
                self.save.store();
                self.hangar_ship = 0;
                self.confirm_reset = false;
                self.audio.play(Sfx::UiOk);
                self.say(text::RESET_DONE);
            } else if c.pressed(Pad::B) {
                self.confirm_reset = false;
                self.audio.play(Sfx::UiBack);
            }
            return;
        }
        if c.nav(Pad::Up) {
            self.cursor = (self.cursor + n - 1) % n;
            self.audio.play(Sfx::UiMove);
        }
        if c.nav(Pad::Down) {
            self.cursor = (self.cursor + 1) % n;
            self.audio.play(Sfx::UiMove);
        }
        let step = if c.nav(Pad::Right) {
            0.1
        } else if c.nav(Pad::Left) {
            -0.1
        } else {
            0.0
        };
        let item = SettingsItem::ALL[self.cursor.min(n - 1)];
        match item {
            SettingsItem::Language => {
                if c.pressed(Pad::A) || step != 0.0 {
                    self.lang = self.lang.toggled();
                    self.save.lang = Some(self.lang);
                    self.save.store();
                    self.audio.play(Sfx::UiOk);
                }
            }
            SettingsItem::Music => {
                if step != 0.0 {
                    self.save.music = (self.save.music + step).clamp(0.0, 1.0);
                    self.save.store();
                    self.audio.play(Sfx::UiMove);
                }
            }
            SettingsItem::Sfx => {
                if step != 0.0 {
                    self.save.sfx = (self.save.sfx + step).clamp(0.0, 1.0);
                    self.save.store();
                    self.audio.play(Sfx::UiMove);
                }
            }
            SettingsItem::Shake => {
                if c.pressed(Pad::A) || step != 0.0 {
                    self.save.shake = !self.save.shake;
                    self.save.store();
                    self.audio.play(Sfx::UiOk);
                }
            }
            SettingsItem::Quality => {
                if c.pressed(Pad::A) || c.pressed(Pad::Left) || c.pressed(Pad::Right) {
                    // Auto, then the three fixed budgets, round again.
                    self.save.quality = (self.save.quality + 1) % 4;
                    if self.save.quality != 0 {
                        self.auto_level = (self.save.quality - 1).min(gfx::LOW);
                        gfx::set_quality(self.auto_level);
                    } else {
                        self.slow_windows = 0;
                        self.fast_windows = 0;
                    }
                    self.save.store();
                    self.audio.play(Sfx::UiOk);
                }
            }
            SettingsItem::Reset => {
                if c.pressed(Pad::A) {
                    self.confirm_reset = true;
                    self.audio.play(Sfx::UiError);
                }
            }
            SettingsItem::Back => {
                if c.pressed(Pad::A) {
                    self.audio.play(Sfx::UiBack);
                    self.go(Screen::Title);
                }
            }
        }
        if c.pressed(Pad::B) {
            self.audio.play(Sfx::UiBack);
            self.go(Screen::Title);
        }
    }

    // ---- Poses, for screenshots -----------------------------------------

    /// Puts the game into a named scene with a plausible amount of play
    /// behind it, so a screenshot shows what a player would really see.
    pub fn pose(&mut self, scene: &str) {
        // Capture and bench pose before the first frame, so sync the field
        // width the battle rules will use for this window.
        gfx::sync_field();
        self.save.seen_intro = true;
        match scene {
            // A numbered hangar pose, for checking one fighter at a time.
            s if s.starts_with("hangar-") => {
                let idx: usize = s["hangar-".len()..].parse().unwrap_or(0);
                self.save.shards = 1280;
                self.save.ships = data::SHIPS.iter().map(|s| s.id.to_string()).collect();
                self.hangar_ship = idx.min(data::SHIPS.len() - 1);
                self.go(Screen::Hangar);
            }
            // A numbered boss pose: 1-4 are the sector bosses, 5 the final.
            s if s.starts_with("boss-") => {
                let n: u32 = s["boss-".len()..].parse().unwrap_or(1);
                let stage = if n >= 5 { levels::FINAL_STAGE } else { n * 8 };
                self.start_run(Mode::Campaign, stage);
                self.stock_modules();
                // Stop while the boss is still on screen, so the bar and the
                // flagship itself can be checked in the capture.
                self.simulate(9.0);
            }
            // Every enemy kind at once, for checking the silhouettes.
            "gallery" => {
                self.start_run(Mode::Campaign, 1);
                if let Some(b) = self.battle.as_mut() {
                    b.enemies.clear();
                    b.shots.clear();
                    b.boss = None;
                    for (i, kind) in levels::Enemy::ALL.iter().enumerate() {
                        let col = (i % 4) as f32;
                        let row = (i / 4) as f32;
                        let x = 52.0 + col * 86.0;
                        let y = 84.0 + row * 102.0;
                        b.enemies.push(crate::game::EnemyUnit {
                            kind: *kind,
                            x,
                            y,
                            vx: 0.0,
                            vy: 0.0,
                            hp: 10.0,
                            max_hp: 10.0,
                            radius: kind.radius(),
                            motion: levels::Motion::Hold,
                            pattern: levels::Pattern::Aimed,
                            every: 999.0,
                            fire: 999.0,
                            home: (x, y),
                            age: 0.0,
                            spin: 0.5 + i as f32 * 0.4,
                            flash: 0.0,
                            shots: 0,
                            shielded: false,
                            elite: i % 4 == 3,
                        });
                    }
                    b.player.x = 180.0;
                    b.player.y = 448.0;
                }
                self.screen = Screen::Battle;
            }
            "cutscene" => {
                self.save.seen_intro = false;
                self.screen = Screen::Cutscene;
                self.cut = 5.0;
            }
            "title" | "title-full" => {
                // A save with a checkpoint behind it, so the menu shows the
                // continue entry a returning player gets.
                self.save.checkpoint = 1;
                self.save.cleared = 8;
                self.save.shards = 640;
                self.save.best_score = 18_450;
                // The full menu: the longest one, with the challenge entry.
                if scene == "title-full" {
                    self.save.core_broken = true;
                }
                self.go(Screen::Title);
            }
            "hangar" => {
                self.save.shards = 1280;
                self.save.ships = data::SHIPS.iter().take(6).map(|s| s.id.to_string()).collect();
                self.save.talents.insert("power".to_string(), 3);
                self.save.talents.insert("armor".to_string(), 2);
                self.save.talents.insert("greed".to_string(), 4);
                self.hangar_ship = 3;
                self.go(Screen::Hangar);
            }
            "map" => {
                self.save.checkpoint = 1;
                self.save.cleared = 8;
                self.go(Screen::Map);
            }
            "settings" => self.go(Screen::Settings),
            "challenge" | "challenge-asc" => {
                self.save.core_broken = true;
                self.save.best_rush = 24_600;
                self.save.best_daily = 12_300;
                self.save.ascension = 3;
                self.go(Screen::Challenge);
                // The ascension row is the one that draws a hint under the list.
                if scene == "challenge-asc" {
                    self.cursor = 3;
                }
            }
            "codex" => {
                self.discover_all();
                self.cursor = 0;
                self.go(Screen::Codex);
            }
            "bossrush" => {
                self.start_run(Mode::BossRush, 1);
                self.stock_modules();
                self.simulate(3.0);
            }
            "abyss" => {
                self.start_run(Mode::Abyss, 3);
                self.stock_modules();
                self.simulate(4.0);
            }
            "ascension" => {
                self.save.ascension = 8;
                self.start_run(Mode::Campaign, 12);
                self.stock_modules();
                self.simulate(4.0);
            }
            "upgrade" => {
                self.start_run(Mode::Campaign, 3);
                self.finish_stage();
            }
            "loot" => {
                self.start_run(Mode::Campaign, 3);
                if let Some(b) = self.battle.as_mut() {
                    b.loot.push(Owned { id: "wingman", rarity: data::Rarity::Epic, level: 1 });
                }
                self.finish_stage();
            }
            "result" => {
                self.start_run(Mode::Campaign, 5);
                self.simulate(20.0);
                self.end_run(Outcome::Defeat);
            }
            "boss" => {
                self.start_run(Mode::Campaign, 8);
                self.stock_modules();
                self.simulate(16.0);
            }
            "combat" => {
                self.start_run(Mode::Campaign, 12);
                self.stock_modules();
                self.simulate(6.0);
            }
            "rift" => {
                self.rift = true;
                self.start_run(Mode::Campaign, 9);
                self.stock_modules();
                self.simulate(7.0);
            }
            "elite" => {
                // A still life of every new hull, with an elite leading them,
                // so a visual check does not depend on the spawn roll.
                self.start_run(Mode::Campaign, 25);
                self.stock_modules();
                // The first two seconds are the "sortie" banner, not play.
                self.simulate(3.6);
                if let Some(b) = self.battle.as_mut() {
                    if let Some(template) = b.enemies.first().cloned() {
                        b.enemies.clear();
                        let kinds = [
                            levels::Enemy::Lancer,
                            levels::Enemy::Bomber,
                            levels::Enemy::Hunter,
                            levels::Enemy::Wisp,
                            levels::Enemy::Warden,
                        ];
                        for (i, kind) in kinds.iter().enumerate() {
                            let mut e = template.clone();
                            e.kind = *kind;
                            e.x = 46.0 + i as f32 * 68.0;
                            e.y = 118.0 + (i % 2) as f32 * 66.0;
                            e.age = 0.4 + i as f32 * 0.2;
                            e.elite = i == 0;
                            e.radius = kind.radius() * if e.elite { 1.22 } else { 1.0 };
                            e.pattern = levels::Pattern::for_enemy(*kind, b.stage.sector);
                            b.enemies.push(e);
                        }
                    }
                }
            }
            _ => self.go(Screen::Title),
        }
    }

    /// Fills the four module slots and rebuilds the stage, so a posed
    /// battle shows the HUD of a run that has been played for a while.
    fn stock_modules(&mut self) {
        let Some(run) = self.run.as_mut() else { return };
        for (id, rarity, level) in [
            ("splitter", data::Rarity::Rare, 2),
            ("missile", data::Rarity::Epic, 1),
            ("capacitor", data::Rarity::Common, 3),
            ("thruster", data::Rarity::Legend, 1),
        ] {
            run.equip(Owned { id, rarity, level });
        }
        self.start_stage();
    }

    /// Plays the battle forward on its own, as a pilot who sweeps the field
    /// and holds the trigger would.
    fn simulate(&mut self, seconds: f32) {
        let mut t = 0.0;
        while t < seconds {
            let Some(b) = self.battle.as_mut() else { break };
            // Sweep wide, then settle towards the middle for the picture.
            let calm = (1.0 - t / seconds).clamp(0.0, 1.0);
            let target = 180.0 + 96.0 * (t * 0.7).sin() * calm;
            let dx = target - b.player.x;
            let dir = if dx > 6.0 {
                1.0
            } else if dx < -6.0 {
                -1.0
            } else {
                0.0
            };
            let up = if b.player.y > 380.0 { -0.4 } else { 0.0 };
            b.update(1.0 / 60.0, (dir, up), true, false);
            // Keep the pilot alive for the picture, by mending rather than
            // by invulnerability, which would blink the fighter out.
            b.player.hull = b.stats.max_hull;
            b.player.shield = b.stats.max_shield;
            b.player.invuln = 0.0;
            t += 1.0 / 60.0;
        }
        self.react();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Controls, Pad};

    fn app() -> App {
        let dir = std::env::temp_dir().join("neon-skies-app-tests");
        App::new(Save::in_dir(dir), Audio::silent())
    }

    /// A tap moves the menu one row, whatever the frame rate: a frame the
    /// game catches up in several slices must not run the menu as often.
    #[test]
    fn a_tap_is_one_menu_step_at_every_frame_rate() {
        for each in [1.0 / 25.0, 1.0 / 30.0, 1.0 / 40.0, 1.0 / 60.0] {
            let mut a = app();
            a.pose("title");
            let n = a.title_items().len();
            let start = a.cursor;
            let mut c = Controls::new();
            c.fake_press(Pad::Down);
            // The main loop's catch-up, exactly as it runs on the device.
            let cap = if each > 0.04 { 1 } else { 4 };
            let (mut left, mut steps) = (each as f32, 0);
            while left > 1e-4 && steps < cap {
                let step = left.min(1.0 / 60.0);
                c.slice(steps == 0);
                a.update(step, &c);
                left -= step;
                steps += 1;
            }
            assert_eq!(a.cursor, (start + 1) % n, "at {:.0} fps", 1.0 / each);
        }
    }

    /// The opening plays at every launch, even for a save that has already
    /// seen it once: it is part of starting the game, not a tutorial flag.
    #[test]
    fn the_opening_plays_on_every_launch() {
        let dir = std::env::temp_dir().join("neon-skies-app-tests");
        let mut save = Save::in_dir(dir);
        save.seen_intro = true;
        let a = App::new(save, Audio::silent());
        assert_eq!(a.screen, Screen::Cutscene);
        // And it can be skipped, so a player is never held in it.
        let mut b = app();
        let mut c = Controls::new();
        c.fake_press(Pad::Start);
        c.slice(true);
        b.update(1.0 / 60.0, &c);
        assert_eq!(b.screen, Screen::Title);
    }

    /// A stage that was played must count towards the result, even when
    /// the run ends without clearing it.
    #[test]
    fn a_defeat_banks_what_the_stage_earned() {        let mut a = app();
        a.pose("result");
        let r = a.result.as_ref().expect("the run should have ended");
        assert!(r.score > 0, "score was {}", r.score);
        assert!(r.kills > 0, "kills were {}", r.kills);
        assert!(r.time > 0.0, "time was {}", r.time);
    }

    /// Retreating from the pause menu banks the same as going down.
    #[test]
    fn a_retreat_banks_what_the_stage_earned() {
        let mut a = app();
        a.start_run(Mode::Campaign, 5);
        a.simulate(12.0);
        let earned = a.battle.as_ref().map_or(0, |b| b.run.score);
        a.end_run(Outcome::Retreat);
        let r = a.result.as_ref().expect("the run should have ended");
        assert_eq!(r.score, earned);
        assert!(r.score > 0, "score was {}", r.score);
    }

    /// Every posed scene must land on the screen it is named for, with a
    /// fighter on the field where the scene is a battle.
    #[test]
    fn every_posed_scene_is_ready_to_draw() {
        for scene in ["cutscene", "title", "hangar", "map", "combat", "boss", "rift", "elite", "upgrade", "loot", "result", "settings", "challenge", "codex", "bossrush", "abyss", "ascension"] {
            let mut a = app();
            a.pose(scene);
            let expected = match scene {
                "cutscene" => Screen::Cutscene,
                "title" => Screen::Title,
                "hangar" => Screen::Hangar,
                "map" => Screen::Map,
                "upgrade" => Screen::Upgrade,
                "loot" => Screen::Loot,
                "result" => Screen::Result,
                "settings" => Screen::Settings,
                "challenge" => Screen::Challenge,
                "codex" => Screen::Codex,
                _ => Screen::Battle,
            };
            assert_eq!(a.screen, expected, "scene {scene}");
            if expected == Screen::Battle {
                let b = a.battle.as_ref().unwrap_or_else(|| panic!("scene {scene} has no battle"));
                assert!(b.player.alive, "scene {scene} has a dead pilot");
                assert!(b.player.hull > 0, "scene {scene} has no hull");
                assert!(!b.run.modules.iter().all(Option::is_none), "scene {scene} shows no modules");
            }
        }
    }
}
