//! The player's progress: shards, talents, unlocked fighters, the sector
//! checkpoint, records and settings, in `GIZLET_SAVE_DIR/neon-skies.txt`
//! (`./save` when run outside a Launcher).
//!
//! The file is plain `key value` lines, so a newer save still loads in an
//! older build and an unknown line is ignored rather than breaking the load.

use crate::data::{self, Ship};
use crate::text::Lang;
use std::collections::BTreeMap;
use std::path::PathBuf;

const FILE: &str = "neon-skies.txt";
/// Bumped when a change makes older saves unreadable.
const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct Save {
    dir: PathBuf,
    pub version: u32,
    /// Neon shards, spent in the hangar.
    pub shards: u32,
    /// Talent id to level.
    pub talents: BTreeMap<String, u32>,
    /// Fighter ids the player may fly.
    pub ships: Vec<String>,
    /// The fighter flown last.
    pub ship: String,
    /// The sector the checkpoint sits at: 1 to 4, or 0 when the campaign has
    /// not been started.
    pub checkpoint: u32,
    /// The highest campaign stage cleared.
    pub cleared: u32,
    /// Whether the Final Core has been broken, which opens endless mode.
    pub core_broken: bool,
    pub best_score: u32,
    pub best_endless: u32,
    /// Post-game records.
    pub best_rush: u32,
    pub best_daily: u32,
    /// The ascension tier chosen for the next campaign run, 0..8.
    pub ascension: u32,
    /// The highest ascension tier whose campaign has been cleared.
    pub ascension_cleared: u32,
    /// Whether the mirrored abyss campaign has been finished.
    pub abyss_cleared: bool,
    /// Bit mask of codex entries the player has discovered.
    pub codex: u32,
    pub runs: u32,
    /// Seconds played, in whole seconds.
    pub playtime: u64,
    pub lang: Option<Lang>,
    pub music: f32,
    pub sfx: f32,
    pub shake: bool,
    /// The drawing budget: 0 picks it by itself, 1 high, 2 medium, 3 low.
    pub quality: u8,
    /// Whether the opening cutscene has been seen.
    pub seen_intro: bool,
    /// The last write failed; shown to the player.
    pub failed: bool,
}

impl Default for Save {
    fn default() -> Save {
        Save {
            dir: PathBuf::from("save"),
            version: VERSION,
            shards: 0,
            talents: BTreeMap::new(),
            ships: data::starter_ids().iter().map(|s| s.to_string()).collect(),
            ship: data::starter_ids()[0].to_string(),
            checkpoint: 0,
            cleared: 0,
            core_broken: false,
            best_score: 0,
            best_endless: 0,
            best_rush: 0,
            best_daily: 0,
            ascension: 0,
            ascension_cleared: 0,
            abyss_cleared: false,
            codex: 0,
            runs: 0,
            playtime: 0,
            lang: None,
            music: 0.7,
            sfx: 0.8,
            shake: true,
            quality: 0,
            seen_intro: false,
            failed: false,
        }
    }
}

impl Save {
    pub fn load() -> Save {
        let dir = std::env::var_os("GIZLET_SAVE_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("save"));
        let mut s = Save { dir, ..Save::default() };
        if let Ok(text) = std::fs::read_to_string(s.dir.join(FILE)) {
            s.parse(&text);
        }
        s
    }

    /// A save in `dir`, for the tests.
    pub fn in_dir(dir: PathBuf) -> Save {
        Save { dir, ..Save::default() }
    }

    fn parse(&mut self, text: &str) {
        for line in text.lines() {
            let Some((k, v)) = line.trim().split_once(' ') else { continue };
            let v = v.trim();
            match k {
                "version" => self.version = v.parse().unwrap_or(self.version),
                "shards" => self.shards = v.parse().unwrap_or(self.shards),
                "talent" => {
                    // `talent <id> <level>`
                    if let Some((id, level)) = v.split_once(' ') {
                        if let Ok(level) = level.trim().parse::<u32>() {
                            self.talents.insert(id.to_string(), level);
                        }
                    }
                }
                "ship" => {
                    if data::ship_by_id(v).is_some() && !self.ships.iter().any(|s| s == v) {
                        self.ships.push(v.to_string());
                    }
                }
                "flying" => {
                    if data::ship_by_id(v).is_some() {
                        self.ship = v.to_string();
                    }
                }
                "checkpoint" => self.checkpoint = v.parse().unwrap_or(self.checkpoint).min(4),
                "cleared" => self.cleared = v.parse().unwrap_or(self.cleared),
                "core" => self.core_broken = v == "1",
                "best" => self.best_score = v.parse().unwrap_or(self.best_score),
                "endless" => self.best_endless = v.parse().unwrap_or(self.best_endless),
                "rush" => self.best_rush = v.parse().unwrap_or(self.best_rush),
                "daily" => self.best_daily = v.parse().unwrap_or(self.best_daily),
                "asc" => self.ascension = v.parse::<u32>().unwrap_or(self.ascension).min(8),
                "asc_done" => self.ascension_cleared = v.parse::<u32>().unwrap_or(self.ascension_cleared).min(8),
                "abyss" => self.abyss_cleared = v == "1",
                "codex" => self.codex = v.parse().unwrap_or(self.codex),
                "runs" => self.runs = v.parse().unwrap_or(self.runs),
                "playtime" => self.playtime = v.parse().unwrap_or(self.playtime),
                "lang" => self.lang = Lang::parse(v),
                "music" => self.music = v.parse::<f32>().unwrap_or(self.music).clamp(0.0, 1.0),
                "sfx" => self.sfx = v.parse::<f32>().unwrap_or(self.sfx).clamp(0.0, 1.0),
                "shake" => self.shake = v != "0",
                "quality" => self.quality = v.parse().unwrap_or(self.quality).min(3),
                "intro" => self.seen_intro = v == "1",
                _ => {}
            }
        }
        // A save that names a fighter it does not own, or a level beyond
        // what is possible, is repaired rather than trusted.
        if !self.ships.iter().any(|s| *s == self.ship) {
            self.ship = self.ships.first().cloned().unwrap_or_else(|| data::starter_ids()[0].to_string());
        }
        if self.ships.is_empty() {
            self.ships = data::starter_ids().iter().map(|s| s.to_string()).collect();
        }
        for (id, level) in self.talents.iter_mut() {
            let max = data::talent_by_id(id).map(|t| t.max).unwrap_or(0);
            *level = (*level).min(max);
            if max == 0 {
                // An unknown talent from a newer build is dropped from the
                // in-memory copy; it stays in the file until the next write.
                *level = 0;
            }
        }
        self.talents.retain(|id, level| *level > 0 && data::talent_by_id(id).is_some());
    }

    fn render(&self) -> String {
        let mut out = format!("version {}\nshards {}\n", self.version, self.shards);
        for (id, level) in &self.talents {
            out.push_str(&format!("talent {id} {level}\n"));
        }
        for ship in &self.ships {
            out.push_str(&format!("ship {ship}\n"));
        }
        out.push_str(&format!("flying {}\n", self.ship));
        out.push_str(&format!("checkpoint {}\n", self.checkpoint));
        out.push_str(&format!("cleared {}\n", self.cleared));
        out.push_str(&format!("core {}\n", self.core_broken as u8));
        out.push_str(&format!("best {}\n", self.best_score));
        out.push_str(&format!("endless {}\n", self.best_endless));
        out.push_str(&format!("rush {}\n", self.best_rush));
        out.push_str(&format!("daily {}\n", self.best_daily));
        out.push_str(&format!("asc {}\n", self.ascension));
        out.push_str(&format!("asc_done {}\n", self.ascension_cleared));
        out.push_str(&format!("abyss {}\n", self.abyss_cleared as u8));
        out.push_str(&format!("codex {}\n", self.codex));
        out.push_str(&format!("runs {}\n", self.runs));
        out.push_str(&format!("playtime {}\n", self.playtime));
        if let Some(lang) = self.lang {
            out.push_str(&format!("lang {}\n", lang.code()));
        }
        out.push_str(&format!("music {:.2}\n", self.music));
        out.push_str(&format!("sfx {:.2}\n", self.sfx));
        out.push_str(&format!("shake {}\n", self.shake as u8));
        out.push_str(&format!("quality {}\n", self.quality));
        out.push_str(&format!("intro {}\n", self.seen_intro as u8));
        out
    }

    /// Writes atomically: a temporary file renamed over the old one.
    pub fn store(&mut self) {
        let tmp = self.dir.join(format!("{FILE}.tmp"));
        let ok = std::fs::create_dir_all(&self.dir).is_ok()
            && std::fs::write(&tmp, self.render()).is_ok()
            && std::fs::rename(&tmp, self.dir.join(FILE)).is_ok();
        self.failed = !ok;
        if !ok {
            eprintln!("neon-skies: could not save to {}", self.dir.display());
        }
    }

    /// The language to show: the player's own choice, else the environment's.
    pub fn language(&self) -> Lang {
        self.lang.unwrap_or_else(Lang::from_env)
    }

    pub fn talent_level(&self, id: &str) -> u32 {
        self.talents.get(id).copied().unwrap_or(0)
    }

    pub fn owns(&self, id: &str) -> bool {
        self.ships.iter().any(|s| s == id)
    }

    pub fn flying(&self) -> &'static Ship {
        data::ship_by_id(&self.ship).unwrap_or(&data::SHIPS[0])
    }

    /// Buys a talent level. Returns false when it is maxed or too dear.
    pub fn buy_talent(&mut self, id: &str) -> bool {
        let Some(talent) = data::talent_by_id(id) else { return false };
        let level = self.talent_level(id);
        let Some(cost) = data::talent_cost(talent, level) else { return false };
        if self.shards < cost {
            return false;
        }
        self.shards -= cost;
        self.talents.insert(id.to_string(), level + 1);
        true
    }

    /// Buys a fighter. Returns false when it is not for sale, already owned
    /// or too dear.
    pub fn buy_ship(&mut self, id: &str) -> bool {
        let Some(ship) = data::ship_by_id(id) else { return false };
        if self.owns(id) || ship.price == 0 || self.shards < ship.price {
            return false;
        }
        self.shards -= ship.price;
        self.ships.push(id.to_string());
        true
    }

    /// Unlocks the fighters a sector's boss gives, and moves the checkpoint
    /// forward. Returns the fighters newly unlocked.
    pub fn clear_sector(&mut self, sector: u32) -> Vec<&'static str> {
        let mut unlocked = Vec::new();
        for ship in data::SHIPS.iter() {
            if ship.sector == sector && !self.owns(ship.id) {
                self.ships.push(ship.id.to_string());
                unlocked.push(ship.id);
            }
        }
        if sector > self.checkpoint {
            self.checkpoint = sector.min(4);
        }
        unlocked
    }

    /// Marks a codex entry discovered. `index` is 0..32: enemies occupy the
    /// first sixteen bits and fighters the next sixteen.
    pub fn discover(&mut self, index: u32) {
        if index < 32 {
            self.codex |= 1u32 << index;
        }
    }

    pub fn discovered(&self, index: u32) -> bool {
        index < 32 && (self.codex & (1u32 << index)) != 0
    }

    pub fn codex_count(&self) -> u32 {
        self.codex.count_ones()
    }

    /// Records a finished run and adds its shards.
    pub fn finish_run(&mut self, score: u32, shards: u32, endless_wave: u32) {
        self.runs += 1;
        self.shards += shards;
        if score > self.best_score {
            self.best_score = score;
        }
        if endless_wave > self.best_endless {
            self.best_endless = endless_wave;
        }
    }

    /// Wipes progress but keeps the player's settings.
    pub fn reset_progress(&mut self) {
        let (lang, music, sfx, shake) = (self.lang, self.music, self.sfx, self.shake);
        *self = Save { dir: self.dir.clone(), lang, music, sfx, shake, ..Save::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("neon-skies-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_new_save_starts_with_three_fighters() {
        let s = Save::default();
        assert_eq!(s.ships.len(), 3);
        assert!(s.owns("pulse") && s.owns("fan") && s.owns("anvil"));
        assert!(!s.owns("lance"));
        assert_eq!(s.shards, 0);
        assert_eq!(s.checkpoint, 0);
    }

    #[test]
    fn a_save_round_trips_through_the_file() {
        let dir = tmp("round");
        let mut s = Save::in_dir(dir.clone());
        s.shards = 1234;
        s.talents.insert("power".into(), 3);
        s.talents.insert("armor".into(), 1);
        s.ships.push("lance".into());
        s.ship = "lance".into();
        s.checkpoint = 2;
        s.cleared = 16;
        s.core_broken = true;
        s.best_score = 99999;
        s.best_endless = 14;
        s.runs = 7;
        s.playtime = 4321;
        s.lang = Some(Lang::En);
        s.music = 0.25;
        s.sfx = 0.5;
        s.shake = false;
        s.seen_intro = true;
        s.store();
        assert!(!s.failed, "the save should have been written");

        let mut t = Save::in_dir(dir.clone());
        t.parse(&std::fs::read_to_string(dir.join(FILE)).unwrap());
        assert_eq!(t, Save { dir: t.dir.clone(), ..s.clone() });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_lines_and_keys_are_ignored() {
        let mut s = Save::default();
        s.parse("shards 50\nsomethingnew 12\ntalent power 2\nbroken line\n\n");
        assert_eq!(s.shards, 50);
        assert_eq!(s.talent_level("power"), 2);
    }

    #[test]
    fn a_talent_beyond_its_cap_is_clamped() {
        let mut s = Save::default();
        s.parse("talent armor 99\ntalent nothere 3\n");
        assert_eq!(s.talent_level("armor"), 5, "armor caps at 5");
        assert_eq!(s.talent_level("nothere"), 0, "an unknown talent is dropped");
    }

    #[test]
    fn a_save_naming_an_unowned_fighter_falls_back() {
        let mut s = Save::default();
        s.parse("flying aurora\n");
        assert_eq!(s.ship, "pulse", "aurora is not owned, so the first owned fighter is flown");
    }

    #[test]
    fn an_unknown_fighter_in_the_list_is_not_added() {
        let mut s = Save::default();
        s.parse("ship notaship\n");
        assert_eq!(s.ships.len(), 3);
    }

    #[test]
    fn buying_a_talent_costs_shards_and_stops_at_the_cap() {
        let mut s = Save::default();
        s.shards = 100_000;
        let talent = data::talent_by_id("revive").unwrap();
        assert!(s.buy_talent("revive"));
        assert_eq!(s.talent_level("revive"), 1);
        assert_eq!(s.shards, 100_000 - talent.base_cost);
        assert!(!s.buy_talent("revive"), "a one-level talent cannot be bought twice");
        assert!(!s.buy_talent("nothere"));
    }

    #[test]
    fn buying_without_enough_shards_fails() {
        let mut s = Save::default();
        s.shards = 10;
        assert!(!s.buy_talent("power"));
        assert_eq!(s.shards, 10, "a failed purchase costs nothing");
        assert_eq!(s.talent_level("power"), 0);
    }

    #[test]
    fn buying_a_fighter_adds_it_once() {
        let mut s = Save::default();
        s.shards = 100_000;
        assert!(s.buy_ship("ember"));
        assert!(s.owns("ember"));
        let after = s.shards;
        assert!(!s.buy_ship("ember"), "already owned");
        assert!(!s.buy_ship("pulse"), "a starter is not for sale");
        assert_eq!(s.shards, after);
    }

    #[test]
    fn clearing_a_sector_unlocks_its_fighter_and_moves_the_checkpoint() {
        let mut s = Save::default();
        let unlocked = s.clear_sector(1);
        assert_eq!(unlocked, vec!["lance"]);
        assert!(s.owns("lance"));
        assert_eq!(s.checkpoint, 1);
        // Clearing an earlier sector again unlocks nothing new and does not
        // move the checkpoint back.
        let again = s.clear_sector(1);
        assert!(again.is_empty());
        s.clear_sector(4);
        assert_eq!(s.checkpoint, 4);
        s.clear_sector(2);
        assert_eq!(s.checkpoint, 4, "the checkpoint never goes back");
    }

    #[test]
    fn finishing_a_run_adds_shards_and_keeps_the_best() {
        let mut s = Save::default();
        s.finish_run(500, 40, 0);
        assert_eq!((s.shards, s.best_score, s.runs), (40, 500, 1));
        s.finish_run(200, 10, 0);
        assert_eq!((s.shards, s.best_score, s.runs), (50, 500, 2), "a worse score does not replace the best");
        s.finish_run(900, 10, 6);
        assert_eq!((s.best_score, s.best_endless), (900, 6));
    }

    #[test]
    fn resetting_keeps_the_settings() {
        let mut s = Save::default();
        s.shards = 500;
        s.lang = Some(Lang::En);
        s.music = 0.1;
        s.shake = false;
        s.talents.insert("power".into(), 4);
        s.reset_progress();
        assert_eq!(s.shards, 0);
        assert!(s.talents.is_empty());
        assert_eq!(s.ships.len(), 3);
        assert_eq!(s.lang, Some(Lang::En), "the language survives");
        assert!((s.music - 0.1).abs() < 1e-6);
        assert!(!s.shake);
    }

    #[test]
    fn volumes_are_clamped_when_read() {
        let mut s = Save::default();
        s.parse("music 5.0\nsfx -2.0\n");
        assert_eq!((s.music, s.sfx), (1.0, 0.0));
    }

    #[test]
    fn writing_into_a_missing_folder_creates_it() {
        let dir = tmp("create").join("deep").join("deeper");
        let mut s = Save::in_dir(dir.clone());
        s.shards = 7;
        s.store();
        assert!(!s.failed);
        assert!(dir.join(FILE).is_file());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }
}
