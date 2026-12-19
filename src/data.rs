//! The fighters, their weapons, the weapon modules, the upgrades and the
//! permanent talents: the game's content as data, with no drawing in it.

use crate::text::Text;

// ---- Rarity ------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Rarity {
    Common,
    Rare,
    Epic,
    Legend,
}

impl Rarity {
    pub const ALL: [Rarity; 4] = [Rarity::Common, Rarity::Rare, Rarity::Epic, Rarity::Legend];

    pub fn name(self) -> Text {
        match self {
            Rarity::Common => crate::text::RARITY_COMMON,
            Rarity::Rare => crate::text::RARITY_RARE,
            Rarity::Epic => crate::text::RARITY_EPIC,
            Rarity::Legend => crate::text::RARITY_LEGEND,
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Rarity::Common => 0x9FB3C8,
            Rarity::Rare => 0x35C8FF,
            Rarity::Epic => 0xC45CFF,
            Rarity::Legend => 0xFFB02E,
        }
    }

    /// How much a module's base effect is multiplied by.
    pub fn scale(self) -> f32 {
        match self {
            Rarity::Common => 1.0,
            Rarity::Rare => 1.5,
            Rarity::Epic => 2.2,
            Rarity::Legend => 3.2,
        }
    }

    /// How many upgrade levels a module of this rarity holds.
    pub fn levels(self) -> u32 {
        match self {
            Rarity::Common => 2,
            Rarity::Rare => 3,
            Rarity::Epic => 4,
            Rarity::Legend => 5,
        }
    }
}

// ---- Fighters ----------------------------------------------------------

/// The shape of a fighter's main gun. Each has its own sound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gun {
    /// Two parallel bolts.
    Twin,
    /// A wide fan of shots.
    Spread,
    /// One heavy shell that hits hard.
    Cannon,
    /// A continuous beam.
    Beam,
    /// Shots that curve toward a target.
    Seeker,
    /// Shots that pass through enemies.
    Pierce,
    /// Shots that burst on impact.
    Burst,
    /// A ring that widens as it travels.
    Ring,
    /// Fast, thin needles.
    Needle,
    /// A wide arc of plasma.
    Arc,
}

impl Gun {
    pub const ALL: [Gun; 10] = [
        Gun::Twin,
        Gun::Spread,
        Gun::Cannon,
        Gun::Beam,
        Gun::Seeker,
        Gun::Pierce,
        Gun::Burst,
        Gun::Ring,
        Gun::Needle,
        Gun::Arc,
    ];
}

/// What makes a fighter special.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trait {
    /// Nothing special: a fair baseline.
    None,
    /// The shield comes back on its own after a few seconds without a hit.
    Regen,
    /// Kills have a chance to drop extra shards.
    Scavenger,
    /// Shots grow stronger the longer the trigger is held.
    Charge,
    /// The fighter is small and hard to hit.
    Tiny,
    /// A graze near a bullet fills the bomb gauge.
    Graze,
    /// The first hit of each stage is absorbed.
    Aegis,
    /// Shots travel faster and reach further.
    Velocity,
    /// Every few seconds a free nova pulse fires.
    Pulse,
}

impl Trait {
    pub fn name(self) -> Text {
        match self {
            Trait::None => Text::new("无", "None"),
            Trait::Regen => Text::new("护盾自愈", "Shield regen"),
            Trait::Scavenger => Text::new("碎片回收", "Scavenger"),
            Trait::Charge => Text::new("蓄能增幅", "Charge"),
            Trait::Tiny => Text::new("微型机体", "Tiny hull"),
            Trait::Graze => Text::new("擦弹充能", "Graze charge"),
            Trait::Aegis => Text::new("首击免疫", "Aegis"),
            Trait::Velocity => Text::new("高速弹道", "Fast shots"),
            Trait::Pulse => Text::new("周期脉冲", "Pulse"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ship {
    pub id: &'static str,
    pub name: Text,
    pub blurb: Text,
    pub gun: Gun,
    pub trait_: Trait,
    /// Logical units per second.
    pub speed: f32,
    pub hull: i32,
    pub shield: i32,
    /// Multiplier on every shot's damage.
    pub power: f32,
    pub bombs: i32,
    /// The ship's colour, as the cartridge and the hull's glow.
    pub color: u32,
    /// Shards to buy it, or 0 when it comes with the game or a sector.
    pub price: u32,
    /// The sector whose boss unlocks it, or 0 when it is bought or free.
    pub sector: u32,
}

pub const SHIPS: [Ship; 16] = [
    Ship {
        id: "pulse",
        name: Text::new("脉冲", "Pulse"),
        blurb: Text::new("均衡的标准机型，双联主炮。", "A balanced frame with twin cannons."),
        gun: Gun::Twin,
        trait_: Trait::None,
        speed: 190.0,
        hull: 3,
        shield: 1,
        power: 1.0,
        bombs: 2,
        color: 0x35E0FF,
        price: 0,
        sector: 0,
    },
    Ship {
        id: "fan",
        name: Text::new("扇羽", "Fan"),
        blurb: Text::new("扇形散射覆盖全场，但单发较弱。", "A wide spread covers the field; each shot is weak."),
        gun: Gun::Spread,
        trait_: Trait::Velocity,
        speed: 205.0,
        hull: 2,
        shield: 1,
        power: 0.8,
        bombs: 2,
        color: 0x7CFF6B,
        price: 0,
        sector: 0,
    },
    Ship {
        id: "anvil",
        name: Text::new("铁砧", "Anvil"),
        blurb: Text::new("重甲重炮，护盾会自行恢复。", "Heavy armor, heavy shells, a shield that recovers."),
        gun: Gun::Cannon,
        trait_: Trait::Regen,
        speed: 160.0,
        hull: 5,
        shield: 2,
        power: 1.35,
        bombs: 1,
        color: 0xFF8A3D,
        price: 0,
        sector: 0,
    },
    Ship {
        id: "lance",
        name: Text::new("光矛", "Lance"),
        blurb: Text::new("持续光束，按住越久越强。", "A continuous beam that strengthens the longer it is held."),
        gun: Gun::Beam,
        trait_: Trait::Charge,
        speed: 180.0,
        hull: 3,
        shield: 1,
        power: 1.0,
        bombs: 2,
        color: 0xFF4FD8,
        price: 0,
        sector: 1,
    },
    Ship {
        id: "wasp",
        name: Text::new("黄蜂", "Wasp"),
        blurb: Text::new("追踪弹自动锁定目标，机体很小。", "Seekers lock on by themselves; the hull is tiny."),
        gun: Gun::Seeker,
        trait_: Trait::Tiny,
        speed: 215.0,
        hull: 2,
        shield: 1,
        power: 0.9,
        bombs: 2,
        color: 0xFFE04A,
        price: 0,
        sector: 2,
    },
    Ship {
        id: "needle",
        name: Text::new("银针", "Needle"),
        blurb: Text::new("高速穿甲弹贯穿整排敌人。", "Fast piercing needles run through a whole column."),
        gun: Gun::Pierce,
        trait_: Trait::Velocity,
        speed: 195.0,
        hull: 3,
        shield: 1,
        power: 1.05,
        bombs: 2,
        color: 0xB8C8FF,
        price: 0,
        sector: 3,
    },
    Ship {
        id: "ember",
        name: Text::new("余烬", "Ember"),
        blurb: Text::new("爆裂弹在命中处炸开，擦弹充能炸弹。", "Burst shells explode on impact; grazing charges bombs."),
        gun: Gun::Burst,
        trait_: Trait::Graze,
        speed: 185.0,
        hull: 3,
        shield: 2,
        power: 1.0,
        bombs: 2,
        color: 0xFF5A4A,
        price: 900,
        sector: 0,
    },
    Ship {
        id: "halo",
        name: Text::new("光环", "Halo"),
        blurb: Text::new("环形弹幕向外扩张，每关首次受击免疫。", "An expanding ring; the first hit each stage is absorbed."),
        gun: Gun::Ring,
        trait_: Trait::Aegis,
        speed: 175.0,
        hull: 4,
        shield: 2,
        power: 1.1,
        bombs: 2,
        color: 0x9D7BFF,
        price: 1600,
        sector: 0,
    },
    Ship {
        id: "shard",
        name: Text::new("碎晶", "Shard"),
        blurb: Text::new("细密针弹连射，击坠掉落更多碎片。", "A dense needle stream; kills drop more shards."),
        gun: Gun::Needle,
        trait_: Trait::Scavenger,
        speed: 200.0,
        hull: 3,
        shield: 1,
        power: 0.95,
        bombs: 3,
        color: 0x4DFFD2,
        price: 2600,
        sector: 0,
    },
    Ship {
        id: "aurora",
        name: Text::new("极光", "Aurora"),
        blurb: Text::new("弧形等离子横扫，周期性自动释放脉冲。", "An arc of plasma, with a free pulse every few seconds."),
        gun: Gun::Arc,
        trait_: Trait::Pulse,
        speed: 190.0,
        hull: 4,
        shield: 2,
        power: 1.2,
        bombs: 3,
        color: 0xFF7BF0,
        price: 4200,
        sector: 0,
    },
    // ---- The second batch: six frames earned with shards ---------------
    Ship {
        id: "nova",
        name: Text::new("新星", "Nova"),
        blurb: Text::new("重型爆裂弹，擦弹时回复护盾。", "Heavy burst shells; grazing rebuilds the shield."),
        gun: Gun::Burst,
        trait_: Trait::Regen,
        speed: 172.0,
        hull: 4,
        shield: 2,
        power: 1.3,
        bombs: 2,
        color: 0xFF9F4A,
        price: 5200,
        sector: 0,
    },
    Ship {
        id: "specter",
        name: Text::new("幽影", "Specter"),
        blurb: Text::new("穿甲光束，机体极小难以命中。", "A piercing beam on a hull too small to hit."),
        gun: Gun::Pierce,
        trait_: Trait::Tiny,
        speed: 210.0,
        hull: 2,
        shield: 1,
        power: 1.15,
        bombs: 2,
        color: 0x8A7BFF,
        price: 6400,
        sector: 0,
    },
    Ship {
        id: "tempest",
        name: Text::new("风暴", "Tempest"),
        blurb: Text::new("密集散射，每关首发免疫。", "A dense spread, with the first hit each stage absorbed."),
        gun: Gun::Spread,
        trait_: Trait::Aegis,
        speed: 198.0,
        hull: 3,
        shield: 2,
        power: 0.95,
        bombs: 3,
        color: 0x4DE0C0,
        price: 7800,
        sector: 0,
    },
    Ship {
        id: "vanguard",
        name: Text::new("先锋", "Vanguard"),
        blurb: Text::new("高速追踪弹，击坠掉落更多碎片。", "Fast seekers; kills drop extra shards."),
        gun: Gun::Seeker,
        trait_: Trait::Scavenger,
        speed: 220.0,
        hull: 3,
        shield: 1,
        power: 1.0,
        bombs: 2,
        color: 0xFFD24A,
        price: 9200,
        sector: 0,
    },
    Ship {
        id: "obelisk",
        name: Text::new("方尖", "Obelisk"),
        blurb: Text::new("扩张环幕，护盾破碎时清场。", "Expanding rings; the shield break clears nearby fire."),
        gun: Gun::Ring,
        trait_: Trait::Graze,
        speed: 168.0,
        hull: 5,
        shield: 2,
        power: 1.25,
        bombs: 2,
        color: 0x5AA8FF,
        price: 11000,
        sector: 0,
    },
    Ship {
        id: "zenith",
        name: Text::new("天顶", "Zenith"),
        blurb: Text::new("贯穿针弹，蓄能越久越强。", "Piercing needles that strengthen as the trigger is held."),
        gun: Gun::Needle,
        trait_: Trait::Charge,
        speed: 205.0,
        hull: 3,
        shield: 2,
        power: 1.1,
        bombs: 3,
        color: 0xFF5FE0,
        price: 13000,
        sector: 0,
    },
];

pub fn ship_by_id(id: &str) -> Option<&'static Ship> {
    SHIPS.iter().find(|s| s.id == id)
}

/// The fighters a new save starts with.
pub fn starter_ids() -> [&'static str; 3] {
    ["pulse", "fan", "anvil"]
}

// ---- Weapon modules ----------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Main,
    Side,
    Shield,
    Engine,
}

impl Slot {
    pub const ALL: [Slot; 4] = [Slot::Main, Slot::Side, Slot::Shield, Slot::Engine];

    pub fn name(self) -> Text {
        match self {
            Slot::Main => crate::text::SLOT_MAIN,
            Slot::Side => crate::text::SLOT_SIDE,
            Slot::Shield => crate::text::SLOT_SHIELD,
            Slot::Engine => crate::text::SLOT_ENGINE,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// What a module does, before its rarity scales it.
#[derive(Clone, Copy, Debug)]
pub struct Module {
    pub id: &'static str,
    pub slot: Slot,
    pub name: Text,
    pub desc: Text,
    /// The effect's size at Common rarity and level 1.
    pub amount: f32,
}

pub const MODULES: [Module; 16] = [
    Module {
        id: "overclock",
        slot: Slot::Main,
        name: Text::new("超频线圈", "Overclock Coil"),
        desc: Text::new("主炮射速提高", "Main gun fires faster"),
        amount: 0.10,
    },
    Module {
        id: "focusing",
        slot: Slot::Main,
        name: Text::new("聚焦透镜", "Focusing Lens"),
        desc: Text::new("主炮伤害提高", "Main gun hits harder"),
        amount: 0.12,
    },
    Module {
        id: "splitter",
        slot: Slot::Main,
        name: Text::new("分束棱镜", "Splitter Prism"),
        desc: Text::new("主炮多打一发", "Main gun fires one more shot"),
        amount: 1.0,
    },
    Module {
        id: "ricochet",
        slot: Slot::Main,
        name: Text::new("跳弹核心", "Ricochet Core"),
        desc: Text::new("主炮子弹命中后弹射", "Main shots bounce to another target"),
        amount: 1.0,
    },
    Module {
        id: "wingman",
        slot: Slot::Side,
        name: Text::new("僚机", "Wingman"),
        desc: Text::new("一架僚机协同射击", "A wingman fires alongside you"),
        amount: 1.0,
    },
    Module {
        id: "mine",
        slot: Slot::Side,
        name: Text::new("布雷器", "Mine Layer"),
        desc: Text::new("周期性向前投出机雷", "Lobs a mine forward every few seconds"),
        amount: 1.0,
    },
    Module {
        id: "missile",
        slot: Slot::Side,
        name: Text::new("导弹舱", "Missile Pod"),
        desc: Text::new("周期性发射追踪导弹", "Fires a homing missile every few seconds"),
        amount: 1.0,
    },
    Module {
        id: "drone",
        slot: Slot::Side,
        name: Text::new("护盾无人机", "Shield Drone"),
        desc: Text::new("无人机拦截附近的子弹", "A drone blocks bullets near you"),
        amount: 1.0,
    },
    Module {
        id: "plating",
        slot: Slot::Shield,
        name: Text::new("装甲板", "Plating"),
        desc: Text::new("机体上限提高", "Raises maximum hull"),
        amount: 1.0,
    },
    Module {
        id: "capacitor",
        slot: Slot::Shield,
        name: Text::new("电容", "Capacitor"),
        desc: Text::new("护盾上限提高", "Raises maximum shield"),
        amount: 1.0,
    },
    Module {
        id: "reflector",
        slot: Slot::Shield,
        name: Text::new("反射镀层", "Reflector"),
        desc: Text::new("护盾破碎时清除周围子弹", "Clears nearby bullets when the shield breaks"),
        amount: 1.0,
    },
    Module {
        id: "magnet",
        slot: Slot::Shield,
        name: Text::new("磁吸线圈", "Magnet Coil"),
        desc: Text::new("拾取范围扩大", "Widens the pickup range"),
        amount: 0.35,
    },
    Module {
        id: "thruster",
        slot: Slot::Engine,
        name: Text::new("推进器", "Thruster"),
        desc: Text::new("移动速度提高", "Raises movement speed"),
        amount: 0.08,
    },
    Module {
        id: "gyro",
        slot: Slot::Engine,
        name: Text::new("陀螺仪", "Gyro"),
        desc: Text::new("受击后的无敌时间延长", "Lengthens the invulnerable time after a hit"),
        amount: 0.25,
    },
    Module {
        id: "afterburner",
        slot: Slot::Engine,
        name: Text::new("加力燃烧室", "Afterburner"),
        desc: Text::new("拾取碎片时短暂加速", "A short speed boost after picking up shards"),
        amount: 1.0,
    },
    Module {
        id: "coolant",
        slot: Slot::Engine,
        name: Text::new("冷却回路", "Coolant Loop"),
        desc: Text::new("炸弹充能更快", "Bombs recharge faster"),
        amount: 0.15,
    },
];

pub fn module_by_id(id: &str) -> Option<&'static Module> {
    MODULES.iter().find(|m| m.id == id)
}

// ---- Synergies ---------------------------------------------------------
//
// A synergy is a set of module ids. Fit every member and its bonus wakes up,
// on top of each module's own effect. They reward keeping a build together
// instead of always taking the single strongest module in a slot.

/// What a completed set does.
#[derive(Clone, Copy, Debug)]
pub enum SynergyEffect {
    /// Multiplies all damage.
    Damage(f32),
    /// Adds to maximum hull and shield.
    Bulk(i32, i32),
    /// Adds to critical chance.
    Crit(f32),
    /// Adds a wingman and a missile pod.
    Escort,
}

#[derive(Clone, Copy, Debug)]
pub struct Synergy {
    pub id: &'static str,
    pub name: Text,
    pub desc: Text,
    /// Every one of these must be fitted; the slots do not matter.
    pub needs: &'static [&'static str],
    pub effect: SynergyEffect,
    pub color: u32,
}

// Each set spans three different slots so all of its pieces can be fitted
// at once: there are only four slots, and one module per slot.
pub const SYNERGIES: [Synergy; 4] = [
    Synergy {
        id: "overdrive",
        name: Text::new("超频矩阵", "Overdrive Matrix"),
        desc: Text::new("超频线圈 + 导弹舱 + 冷却回路：伤害 +35%", "Overclock + Missile + Coolant: +35% damage"),
        needs: &["overclock", "missile", "coolant"],
        effect: SynergyEffect::Damage(0.35),
        color: 0xFFB02E,
    },
    Synergy {
        id: "bulwark",
        name: Text::new("固守壁垒", "Bulwark"),
        desc: Text::new("装甲板 + 护盾无人机 + 陀螺仪：机体 +2，护盾 +2", "Plating + Shield Drone + Gyro: +2 hull, +2 shield"),
        needs: &["plating", "drone", "gyro"],
        effect: SynergyEffect::Bulk(2, 2),
        color: 0x35E0FF,
    },
    Synergy {
        id: "swarm",
        name: Text::new("蜂群协议", "Swarm Protocol"),
        desc: Text::new("分束棱镜 + 僚机 + 加力燃烧室：追加僚机与导弹", "Splitter + Wingman + Afterburner: an extra wingman and missiles"),
        needs: &["splitter", "wingman", "afterburner"],
        effect: SynergyEffect::Escort,
        color: 0x7CFF6B,
    },
    Synergy {
        id: "precision",
        name: Text::new("精准回路", "Precision Loop"),
        desc: Text::new("聚焦透镜 + 磁吸线圈 + 冷却回路：暴击 +18%", "Focusing + Magnet + Coolant: +18% critical chance"),
        needs: &["focusing", "magnet", "coolant"],
        effect: SynergyEffect::Crit(0.18),
        color: 0xFF4FD8,
    },
];

/// Which synergies are active for a set of four fitted modules.
pub fn active_synergies(modules: &[Option<Owned>; 4]) -> Vec<&'static Synergy> {
    let fitted: Vec<&str> = modules.iter().flatten().map(|m| m.id).collect();
    SYNERGIES
        .iter()
        .filter(|s| s.needs.iter().all(|need| fitted.contains(need)))
        .collect()
}

/// A module the player has found: which one, how rare, how far upgraded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Owned {
    pub id: &'static str,
    pub rarity: Rarity,
    pub level: u32,
}

impl Owned {
    pub fn module(&self) -> &'static Module {
        module_by_id(self.id).expect("an owned module is a known module")
    }

    /// The effect's size at this rarity and level. A whole-number effect
    /// (one more shot, one more hull) rounds up, so every level is felt.
    pub fn effect(&self) -> f32 {
        let base = self.module().amount;
        let raw = base * self.rarity.scale() * (1.0 + 0.35 * (self.level.saturating_sub(1) as f32));
        if base.fract() == 0.0 && base >= 1.0 {
            raw.round().max(1.0)
        } else {
            raw
        }
    }

    pub fn maxed(&self) -> bool {
        self.level >= self.rarity.levels()
    }
}

// ---- Upgrades ----------------------------------------------------------

/// A one-off boost picked between stages. Unlike modules these stack for the
/// whole run and are not tied to a slot.
#[derive(Clone, Copy, Debug)]
pub struct Upgrade {
    pub id: &'static str,
    pub name: Text,
    pub desc: Text,
    pub amount: f32,
    /// How many times it can be taken in one run.
    pub max: u32,
}

pub const UPGRADES: [Upgrade; 14] = [
    Upgrade { id: "dmg", name: Text::new("火力校准", "Fire Calibration"), desc: Text::new("全部伤害 +12%", "All damage +12%"), amount: 0.12, max: 8 },
    Upgrade { id: "rate", name: Text::new("速射机构", "Rapid Mechanism"), desc: Text::new("射速 +8%", "Fire rate +8%"), amount: 0.08, max: 6 },
    Upgrade { id: "hull", name: Text::new("应急修补", "Field Repair"), desc: Text::new("机体上限 +1 并回复 1 点", "Hull +1 and repair 1"), amount: 1.0, max: 5 },
    Upgrade { id: "shield", name: Text::new("护盾电池", "Shield Cell"), desc: Text::new("护盾上限 +1", "Shield +1"), amount: 1.0, max: 4 },
    Upgrade { id: "bomb", name: Text::new("新星装药", "Nova Charge"), desc: Text::new("炸弹上限 +1 并补充 1 枚", "Bombs +1 and refill 1"), amount: 1.0, max: 3 },
    Upgrade { id: "magnet", name: Text::new("引力透镜", "Gravity Lens"), desc: Text::new("拾取范围 +30%", "Pickup range +30%"), amount: 0.30, max: 4 },
    Upgrade { id: "crit", name: Text::new("弱点扫描", "Weakpoint Scan"), desc: Text::new("暴击率 +6%", "Critical chance +6%"), amount: 0.06, max: 5 },
    Upgrade { id: "greed", name: Text::new("碎片富集", "Shard Enrichment"), desc: Text::new("碎片获取 +20%", "Shards +20%"), amount: 0.20, max: 5 },
    Upgrade { id: "pierce", name: Text::new("穿甲弹芯", "Piercing Core"), desc: Text::new("子弹多穿透一个目标", "Shots pierce one more target"), amount: 1.0, max: 2 },
    Upgrade { id: "spread", name: Text::new("弹道分裂", "Trajectory Split"), desc: Text::new("主炮多一发", "One more main shot"), amount: 1.0, max: 3 },
    Upgrade { id: "regen", name: Text::new("纳米修复", "Nano Repair"), desc: Text::new("每过一关回复 1 点机体", "Repair 1 hull after each stage"), amount: 1.0, max: 3 },
    Upgrade { id: "nova", name: Text::new("新星余波", "Nova Aftermath"), desc: Text::new("炸弹范围 +25%", "Bomb radius +25%"), amount: 0.25, max: 3 },
    Upgrade { id: "combo", name: Text::new("连击保持", "Combo Keeper"), desc: Text::new("连击中断更慢", "The combo drops off more slowly"), amount: 0.35, max: 3 },
    Upgrade { id: "luck", name: Text::new("稀有探测", "Rarity Scanner"), desc: Text::new("掉落稀有度提高", "Drops are more often rare"), amount: 0.15, max: 4 },
];

pub fn upgrade_by_id(id: &str) -> Option<&'static Upgrade> {
    UPGRADES.iter().find(|u| u.id == id)
}

// ---- Talents -----------------------------------------------------------

/// A permanent boost bought with shards in the hangar.
#[derive(Clone, Copy, Debug)]
pub struct Talent {
    pub id: &'static str,
    pub name: Text,
    pub desc: Text,
    pub amount: f32,
    pub max: u32,
    /// The price of the first level; each level costs 60% more.
    pub base_cost: u32,
}

pub const TALENTS: [Talent; 9] = [
    Talent { id: "power", name: Text::new("火力强化", "Firepower"), desc: Text::new("全部伤害 +5%", "All damage +5%"), amount: 0.05, max: 10, base_cost: 120 },
    Talent { id: "armor", name: Text::new("装甲强化", "Armor"), desc: Text::new("机体上限 +1", "Hull +1"), amount: 1.0, max: 5, base_cost: 300 },
    Talent { id: "shield", name: Text::new("护盾强化", "Shield"), desc: Text::new("护盾上限 +1", "Shield +1"), amount: 1.0, max: 4, base_cost: 400 },
    Talent { id: "bomb", name: Text::new("炸弹扩容", "Bomb Rack"), desc: Text::new("炸弹上限 +1", "Bombs +1"), amount: 1.0, max: 3, base_cost: 500 },
    Talent { id: "greed", name: Text::new("碎片回收", "Shard Recovery"), desc: Text::new("碎片获取 +10%", "Shards +10%"), amount: 0.10, max: 8, base_cost: 150 },
    Talent { id: "luck", name: Text::new("稀有勘探", "Rarity Survey"), desc: Text::new("掉落稀有度提高", "Drops are more often rare"), amount: 0.06, max: 5, base_cost: 260 },
    Talent { id: "magnet", name: Text::new("磁力增幅", "Magnet Boost"), desc: Text::new("拾取范围 +15%", "Pickup range +15%"), amount: 0.15, max: 4, base_cost: 180 },
    Talent { id: "revive", name: Text::new("应急重启", "Emergency Restart"), desc: Text::new("每局可复活一次", "Revive once per run"), amount: 1.0, max: 1, base_cost: 2500 },
    Talent { id: "start", name: Text::new("起始资金", "Starting Purse"), desc: Text::new("开局自带 150 碎片", "Start each run with 150 shards"), amount: 150.0, max: 3, base_cost: 220 },
];

pub fn talent_by_id(id: &str) -> Option<&'static Talent> {
    TALENTS.iter().find(|t| t.id == id)
}

/// The price of a talent's next level, or None when it is maxed.
pub fn talent_cost(talent: &Talent, level: u32) -> Option<u32> {
    if level >= talent.max {
        return None;
    }
    let mut cost = talent.base_cost as f32;
    for _ in 0..level {
        cost *= 1.6;
    }
    Some((cost / 10.0).round() as u32 * 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_fighters_with_distinct_ids_and_guns() {
        assert_eq!(SHIPS.len(), 16);
        let mut ids: Vec<&str> = SHIPS.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 16, "ids must be distinct");
        // The first ten fighters each field a distinct gun; the second batch
        // reuses guns with new traits and hulls, so variety comes from the
        // combination rather than requiring ten more weapon types.
        let mut guns: Vec<Gun> = SHIPS.iter().take(10).map(|s| s.gun).collect();
        guns.sort_by_key(|g| *g as u8);
        guns.dedup();
        assert_eq!(guns.len(), 10, "the original ten still cover every gun");
    }

    #[test]
    fn synergies_need_all_their_modules() {
        for s in &SYNERGIES {
            assert!(s.needs.len() >= 2, "{} needs a real combination", s.id);
            assert!(s.needs.iter().all(|id| module_by_id(id).is_some()), "{} names known modules", s.id);
            assert!(!s.name.get(crate::text::Lang::Zh).is_empty() && !s.desc.get(crate::text::Lang::En).is_empty(), "{} is named and described", s.id);
            assert_ne!(s.color, 0, "{} has a colour", s.id);
            // No two pieces may share a slot, or the set could never be worn.
            let mut slots: Vec<Slot> = s.needs.iter().map(|id| module_by_id(id).unwrap().slot).collect();
            slots.sort_by_key(|sl| *sl as u8);
            slots.dedup();
            assert_eq!(slots.len(), s.needs.len(), "{} has a slot conflict", s.id);
        }
        // A part set does not wake a synergy.
        let mut modules: [Option<Owned>; 4] = [None; 4];
        modules[0] = Some(Owned { id: "overclock", rarity: Rarity::Common, level: 1 });
        assert!(active_synergies(&modules).is_empty());
        // The full set does: overclock(Main), missile(Side), coolant(Engine).
        modules[1] = Some(Owned { id: "missile", rarity: Rarity::Common, level: 1 });
        modules[3] = Some(Owned { id: "coolant", rarity: Rarity::Common, level: 1 });
        assert!(active_synergies(&modules).iter().any(|s| s.id == "overdrive"));
    }

    #[test]
    fn every_fighter_has_a_gun_with_a_sound() {
        for ship in &SHIPS {
            assert!(Gun::ALL.contains(&ship.gun), "{} has a known gun", ship.id);
        }
    }

    #[test]
    fn exactly_three_starters_and_the_rest_unlock() {
        let starters = starter_ids();
        assert_eq!(starters.len(), 3);
        for id in starters {
            let ship = ship_by_id(id).expect("a starter exists");
            assert_eq!(ship.price, 0);
            assert_eq!(ship.sector, 0, "a starter is not sector-locked");
        }
        let free = SHIPS.iter().filter(|s| s.price == 0 && s.sector == 0).count();
        assert_eq!(free, 3, "only the starters are free from the start");
        for ship in &SHIPS {
            assert!(ship.price > 0 || ship.sector > 0 || starters.contains(&ship.id), "{} unlocks somehow", ship.id);
        }
    }

    #[test]
    fn every_module_and_upgrade_is_reachable_by_id() {
        for m in &MODULES {
            assert!(module_by_id(m.id).is_some());
        }
        for u in &UPGRADES {
            assert!(upgrade_by_id(u.id).is_some());
            assert!(u.max >= 1);
        }
        for t in &TALENTS {
            assert!(talent_by_id(t.id).is_some());
            assert!(t.max >= 1);
        }
    }

    #[test]
    fn modules_cover_every_slot() {
        for slot in Slot::ALL {
            assert!(MODULES.iter().any(|m| m.slot == slot), "{slot:?} has modules");
        }
    }

    #[test]
    fn rarity_raises_a_module_effect() {
        for m in &MODULES {
            let common = Owned { id: m.id, rarity: Rarity::Common, level: 1 }.effect();
            let legend = Owned { id: m.id, rarity: Rarity::Legend, level: 1 }.effect();
            assert!(legend >= common, "{} should not get weaker with rarity", m.id);
            let levelled = Owned { id: m.id, rarity: Rarity::Common, level: 2 }.effect();
            assert!(levelled >= common, "{} should not get weaker with level", m.id);
        }
    }

    #[test]
    fn whole_number_effects_stay_whole() {
        let o = Owned { id: "plating", rarity: Rarity::Common, level: 1 };
        assert_eq!(o.effect(), 1.0);
        let legend = Owned { id: "plating", rarity: Rarity::Legend, level: 1 };
        assert_eq!(legend.effect().fract(), 0.0, "hull points are whole numbers");
    }

    #[test]
    fn a_module_is_maxed_at_its_rarity_level_count() {
        for rarity in Rarity::ALL {
            let at = Owned { id: "overclock", rarity, level: rarity.levels() };
            let past = Owned { id: "overclock", rarity, level: rarity.levels() + 3 };
            assert!(at.maxed() && past.maxed());
            if rarity.levels() > 1 {
                let before = Owned { id: "overclock", rarity, level: rarity.levels() - 1 };
                assert!(!before.maxed());
            }
        }
    }

    #[test]
    fn talent_prices_rise_and_stop_at_the_cap() {
        for t in &TALENTS {
            let mut last = 0;
            for level in 0..t.max {
                let cost = talent_cost(t, level).expect("below the cap there is a price");
                assert!(cost > last, "{} should get dearer", t.id);
                last = cost;
            }
            assert_eq!(talent_cost(t, t.max), None, "{} is maxed", t.id);
            assert_eq!(talent_cost(t, t.max + 5), None);
        }
    }

    #[test]
    fn rarities_are_ordered_and_named() {
        assert!(Rarity::Common < Rarity::Rare && Rarity::Rare < Rarity::Epic && Rarity::Epic < Rarity::Legend);
        for r in Rarity::ALL {
            assert!(!r.name().zh.is_empty() && !r.name().en.is_empty());
            assert!(r.scale() >= 1.0);
            assert!(r.levels() >= 1);
        }
    }
}
