//! Interface strings in Simplified Chinese and English, chosen by
//! `GIZLET_LANG` or the player's own choice.

/// A string in both languages the game shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Text {
    pub zh: &'static str,
    pub en: &'static str,
}

impl Text {
    pub const fn new(zh: &'static str, en: &'static str) -> Text {
        Text { zh, en }
    }

    pub fn get(self, lang: Lang) -> &'static str {
        match lang {
            Lang::Zh => self.zh,
            Lang::En => self.en,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    /// The language to start in: `GIZLET_LANG` when the Launcher sets one,
    /// Simplified Chinese otherwise.
    pub fn from_env() -> Lang {
        match std::env::var("GIZLET_LANG").map(|v| v.to_ascii_lowercase()) {
            Ok(v) if v.starts_with("en") => Lang::En,
            _ => Lang::Zh,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Zh => "zh",
            Lang::En => "en",
        }
    }

    pub fn parse(s: &str) -> Option<Lang> {
        match s {
            "zh" => Some(Lang::Zh),
            "en" => Some(Lang::En),
            _ => None,
        }
    }

    pub fn toggled(self) -> Lang {
        match self {
            Lang::Zh => Lang::En,
            Lang::En => Lang::Zh,
        }
    }
}

// ---- Cutscene ----------------------------------------------------------

pub const CUT_1: Text = Text::new("公元 2187 年，轨道都市「霓虹」被核心网络接管。", "2187. The orbital city NEON fell to the Core Network.");
pub const CUT_2: Text = Text::new("最后一支自由舰队，只剩下十架原型机。", "The last free squadron has ten prototypes left.");
pub const CUT_3: Text = Text::new("穿过四个星区，击碎核心——或者熄灭在霓虹里。", "Cross four sectors. Break the Core. Or fade into the neon.");
pub const SKIP: Text = Text::new("A 跳过", "A to skip");

// ---- Menus -------------------------------------------------------------

pub const TITLE_SUB: Text = Text::new("霓虹空战", "A NEON BULLET-HELL ROGUELITE");
pub const START: Text = Text::new("开始游戏", "Start");
pub const CONTINUE: Text = Text::new("继续", "Continue");
pub const HANGAR: Text = Text::new("机库", "Hangar");
pub const ENDLESS: Text = Text::new("无限挑战", "Endless");
pub const CHALLENGE: Text = Text::new("挑战模式", "Challenges");
pub const BOSS_RUSH: Text = Text::new("首领连战", "Boss rush");
pub const DAILY: Text = Text::new("每日挑战", "Daily run");
pub const ABYSS: Text = Text::new("深渊镜像", "Abyss");
pub const ASCENSION: Text = Text::new("升华难度", "Ascension");
pub const CODEX: Text = Text::new("图鉴", "Codex");
pub const SETTINGS: Text = Text::new("设置", "Settings");
pub const BACK: Text = Text::new("返回", "Back");
pub const CONFIRM: Text = Text::new("确认", "Confirm");
pub const CANCEL: Text = Text::new("取消", "Cancel");

// ---- Settings ----------------------------------------------------------

pub const LANGUAGE: Text = Text::new("语言", "Language");
pub const LANGUAGE_ZH: Text = Text::new("简体中文", "简体中文");
pub const LANGUAGE_EN: Text = Text::new("English", "English");
pub const MUSIC: Text = Text::new("音乐音量", "Music");
pub const SFX: Text = Text::new("音效音量", "Sound");
pub const SHAKE: Text = Text::new("屏幕震动", "Screen shake");
pub const ON: Text = Text::new("开", "On");
pub const OFF: Text = Text::new("关", "Off");
pub const QUALITY: Text = Text::new("画面质量", "Quality");
pub const Q_AUTO: Text = Text::new("自动", "Auto");
pub const Q_HIGH: Text = Text::new("高", "High");
pub const Q_MEDIUM: Text = Text::new("中", "Medium");
pub const Q_LOW: Text = Text::new("低", "Low");
/// Presses the input layer dropped because the device reported one press
/// more than once. Shown only when it happens.
pub const DUPES: Text = Text::new("重复按键", "Dup presses");
pub const RESET_SAVE: Text = Text::new("清除存档", "Erase save");
pub const RESET_ASK: Text = Text::new("确定清除全部进度？", "Erase all progress?");
pub const RESET_DONE: Text = Text::new("进度已清除", "Progress erased");

// ---- Hangar ------------------------------------------------------------

pub const CHOOSE_SHIP: Text = Text::new("选择战机", "Choose a fighter");
pub const SHIP_LOCKED: Text = Text::new("未解锁", "Locked");
pub const TALENTS: Text = Text::new("天赋", "Talents");
pub const SHARDS: Text = Text::new("霓虹碎片", "Neon shards");
pub const COST: Text = Text::new("消耗", "Cost");
pub const MAXED: Text = Text::new("已满级", "Maxed");
pub const BUY: Text = Text::new("升级", "Upgrade");
pub const NOT_ENOUGH: Text = Text::new("碎片不足", "Not enough shards");
pub const STAT_SPEED: Text = Text::new("速度", "Speed");
pub const STAT_ARMOR: Text = Text::new("装甲", "Armor");
pub const STAT_POWER: Text = Text::new("火力", "Power");
pub const STAT_BOMBS: Text = Text::new("炸弹", "Bombs");
pub const ABILITY: Text = Text::new("特性", "Trait");

// ---- Chapter map -------------------------------------------------------

pub const SECTOR: Text = Text::new("星区", "Sector");
pub const STAGE: Text = Text::new("关卡", "Stage");
pub const BOSS: Text = Text::new("首领", "Boss");
pub const FINAL_BOSS: Text = Text::new("最终核心", "Final Core");
pub const LAUNCH: Text = Text::new("出击", "Launch");
pub const CLEARED: Text = Text::new("已通关", "Cleared");
pub const RIFT: Text = Text::new("裂隙副本", "Rift");
pub const RIFT_DESC: Text = Text::new("限时高密度房间，掉落更好", "A timed, denser room with better loot");
pub const RIFT_ENTER: Text = Text::new("进入裂隙", "Enter the rift");
pub const RIFT_SKIP: Text = Text::new("跳过", "Skip");
pub const RIFT_TIMER: Text = Text::new("限时", "Time");
pub const CHECKPOINT: Text = Text::new("进度已保存", "Progress saved");

// ---- Battle ------------------------------------------------------------

pub const GET_READY: Text = Text::new("准备", "Get ready");
pub const GO: Text = Text::new("出击！", "Go!");
pub const WARNING: Text = Text::new("警告：首领接近", "WARNING: BOSS APPROACHING");
pub const PAUSED: Text = Text::new("暂停", "Paused");
pub const RESUME: Text = Text::new("继续战斗", "Resume");
pub const QUIT_RUN: Text = Text::new("放弃本局", "Abandon run");
pub const SCORE: Text = Text::new("得分", "Score");
pub const COMBO: Text = Text::new("连击", "Combo");
pub const HULL: Text = Text::new("机体", "Hull");
pub const SHIELD: Text = Text::new("护盾", "Shield");
pub const BOMB: Text = Text::new("炸弹", "Bomb");
pub const STAGE_CLEAR: Text = Text::new("关卡突破", "Stage clear");
pub const BOSS_DOWN: Text = Text::new("首领击破", "Boss down");
pub const TIME: Text = Text::new("用时", "Time");

// ---- Upgrades and loot -------------------------------------------------

pub const PICK_UPGRADE: Text = Text::new("选择强化", "Choose an upgrade");
pub const LOOT: Text = Text::new("战利品", "Loot");
pub const EQUIP: Text = Text::new("装备", "Equip");
pub const SLOT_MAIN: Text = Text::new("主炮", "Main");
pub const SLOT_SIDE: Text = Text::new("副炮", "Side");
pub const SLOT_SHIELD: Text = Text::new("护盾", "Shield");
pub const SLOT_ENGINE: Text = Text::new("引擎", "Engine");
pub const RARITY_COMMON: Text = Text::new("普通", "Common");
pub const RARITY_RARE: Text = Text::new("精良", "Rare");
pub const RARITY_EPIC: Text = Text::new("史诗", "Epic");
pub const RARITY_LEGEND: Text = Text::new("传说", "Legendary");
pub const NEW_MODULE: Text = Text::new("新模块", "New module");
pub const REPLACE: Text = Text::new("替换", "Replace");
pub const KEEP: Text = Text::new("保留当前", "Keep current");

// ---- Results -----------------------------------------------------------

pub const VICTORY: Text = Text::new("核心已击碎", "The Core is broken");
pub const DEFEAT: Text = Text::new("机体坠毁", "Fighter lost");
pub const RETREAT: Text = Text::new("任务中止", "Run abandoned");
pub const SHARDS_EARNED: Text = Text::new("获得碎片", "Shards earned");
pub const BEST: Text = Text::new("最高分", "Best");
pub const NEW_BEST: Text = Text::new("新纪录！", "New record!");
pub const NEXT: Text = Text::new("继续", "Next");
pub const TO_HANGAR: Text = Text::new("返回机库", "Back to hangar");
pub const ENDLESS_WAVE: Text = Text::new("波次", "Wave");
pub const ENDLESS_LOCKED: Text = Text::new("击破最终核心后解锁", "Break the Final Core to unlock");

// ---- Challenges --------------------------------------------------------

pub const CHALLENGE_SUB: Text = Text::new("击破核心后的进阶挑战", "Post-game challenges");
pub const ASCENSION_HINT: Text = Text::new("左右调整难度，A 以此难度出击", "Left/right to set tier, A to launch");
pub const TIER: Text = Text::new("难度", "Tier");
pub const BEST_RUSH: Text = Text::new("连战最高分", "Best rush");
pub const BEST_DAILY: Text = Text::new("每日最高分", "Best daily");
pub const ABYSS_DONE: Text = Text::new("已征服", "Conquered");
pub const DAILY_TODAY: Text = Text::new("今日固定种子，所有玩家同一战场", "One fixed field for everyone today");
pub const CODEX_SUB: Text = Text::new("图鉴 · 已发现", "Codex · discovered");
pub const CODEX_ENEMIES: Text = Text::new("敌人", "Enemies");
pub const CODEX_SHIPS: Text = Text::new("战机", "Fighters");
pub const CODEX_UNKNOWN: Text = Text::new("未发现", "Undiscovered");
/// Shown when fitting a module wakes a synergy.
pub const SYNERGY_ON: Text = Text::new("套装激活", "Set active");

// ---- Hints -------------------------------------------------------------

pub const HINT_MOVE: Text = Text::new("方向键移动 · 按住 A 开火 · B 炸弹", "D-pad move · hold A to fire · B bombs");
pub const HINT_MENU: Text = Text::new("A 确认 · B 返回", "A confirm · B back");
pub const HINT_PAUSE: Text = Text::new("Start 暂停", "Start pauses");
pub const SAVE_FAILED: Text = Text::new("存档写入失败", "Could not write the save");
pub const LOADING: Text = Text::new("载入中", "Loading");
/// Attribution shown on the title screen and the opening cutscene.
pub const CREDIT: Text = Text::new(
    "© 2026 圆教授 · 代码采用 MIT 许可，欢迎社区自由游玩与贡献。",
    "© 2026 Prof. Yuan · MIT licensed. Free to play and open to community contributions.",
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_string_has_both_languages() {
        let all = [
            CUT_1, CUT_2, CUT_3, SKIP, TITLE_SUB, START, CONTINUE, HANGAR, ENDLESS, CHALLENGE, BOSS_RUSH, DAILY,
            ABYSS, ASCENSION, CODEX, SETTINGS, BACK, CONFIRM, CANCEL,
            LANGUAGE, MUSIC, SFX, SHAKE, ON, OFF, RESET_SAVE, RESET_ASK, RESET_DONE, CHOOSE_SHIP, SHIP_LOCKED, TALENTS,
            SHARDS, COST, MAXED, BUY, NOT_ENOUGH, SECTOR, STAGE, BOSS, FINAL_BOSS, LAUNCH, CLEARED, RIFT, RIFT_DESC,
            RIFT_ENTER, RIFT_SKIP, RIFT_TIMER, CHECKPOINT, GET_READY, GO, WARNING, PAUSED, RESUME, QUIT_RUN, SCORE,
            COMBO, HULL, SHIELD, BOMB, STAGE_CLEAR, BOSS_DOWN, TIME, PICK_UPGRADE, LOOT, EQUIP, VICTORY, DEFEAT,
            RETREAT, SHARDS_EARNED, BEST, NEW_BEST, NEXT, TO_HANGAR, ENDLESS_WAVE, ENDLESS_LOCKED, HINT_MOVE,
            HINT_MENU, HINT_PAUSE, SAVE_FAILED, LOADING, CHALLENGE_SUB, ASCENSION_HINT, TIER, BEST_RUSH,
            BEST_DAILY, ABYSS_DONE, DAILY_TODAY, CODEX_SUB, CODEX_ENEMIES, CODEX_SHIPS, CODEX_UNKNOWN, SYNERGY_ON,
            CREDIT,
        ];
        for t in all {
            assert!(!t.zh.is_empty() && !t.en.is_empty());
        }
    }

    #[test]
    fn language_codes_round_trip() {
        for lang in [Lang::Zh, Lang::En] {
            assert_eq!(Lang::parse(lang.code()), Some(lang));
            assert_eq!(lang.toggled().toggled(), lang);
        }
        assert_eq!(Lang::parse("fr"), None);
    }

    #[test]
    fn text_follows_the_language() {
        assert_eq!(START.get(Lang::Zh), "开始游戏");
        assert_eq!(START.get(Lang::En), "Start");
    }
}
