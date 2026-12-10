//! Every screen the game shows, drawn from the app's state: the cutscene,
//! the menus, the hangar, the sector map, the battle with its HUD, the
//! upgrade and loot screens, the result and the settings.
//!
//! Everything is laid out in logical units: 480 tall, and as wide as the
//! window's shape allows. The battle's HUD sits in the margins beside the
//! playfield when there is room, and folds onto the field when there is not.

use crate::app::{App, Outcome, Screen, SettingsItem};
use crate::art;
use crate::data::{self, Owned};
use crate::game::{Battle, Phase, PLAYER_RADIUS};
use crate::gfx::{self, fade, rgb, Align, View};
use crate::input::{Controls, Pad};
use crate::levels::{self, Kind, Sector};
use crate::text::{self, Lang, Text};

const FLYING: Text = Text::new("出战中", "Flying");
const OWNED: Text = Text::new("已拥有", "Owned");
const UNLOCK_BY: Text = Text::new("击败该星区首领解锁", "Beat this sector's boss to unlock");
const UNLOCKED: Text = Text::new("解锁战机", "Fighters unlocked");
const KILLS: Text = Text::new("击坠", "Kills");
const NONE: Text = Text::new("空", "Empty");
const REACHED: Text = Text::new("抵达", "Reached");

fn tr(app: &App, t: Text) -> &'static str {
    t.get(app.lang)
}

/// The width of the menus' column, and where it starts.
fn box_w(view: &View) -> f32 {
    (view.w - 24.0).min(560.0)
}

fn box_x(view: &View) -> f32 {
    (view.w - box_w(view)) / 2.0
}

fn format_time(t: f32) -> String {
    let s = t as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A module's effect, as a number to show beside its description.
fn effect_text(m: Owned) -> String {
    let base = m.module().amount;
    if base.fract() == 0.0 && base >= 1.0 {
        format!("+{}", m.effect() as i32)
    } else {
        format!("+{:.0}%", m.effect() * 100.0)
    }
}

pub fn draw(app: &App, view: &View, c: &Controls) {
    app.backdrop.draw(view, app.sector(), app.fx.flash);
    match app.screen {
        Screen::Cutscene => cutscene(app, view),
        Screen::Title => title(app, view),
        Screen::Hangar => hangar(app, view),
        Screen::Map => map(app, view),
        Screen::Battle => battle(app, view),
        Screen::Upgrade => upgrade(app, view),
        Screen::Loot => loot(app, view),
        Screen::Result => result(app, view),
        Screen::Settings => settings(app, view, c),
    }
    // Lights from menus and the map, in one pass, then the flash on top.
    gfx::flush_lights();
    app.fx.draw_flash(view.w, view.h);
    note(app, view);
    hint(app, view, c);
}

/// A short message across the top of the screen.
fn note(app: &App, view: &View) {
    let Some((msg, left)) = &app.note else { return };
    let a = (*left / 0.4).clamp(0.0, 1.0);
    let w = gfx::measure(msg, 13.0) + 26.0;
    let x = view.w / 2.0 - w / 2.0;
    art::panel(x, 6.0, w, 24.0, art::YELLOW, a);
    gfx::text(msg, view.w / 2.0, 11.0, 13.0, fade(rgb(art::TEXT), a), Align::Center);
}

/// The line at the bottom that says what the buttons do.
fn hint(app: &App, view: &View, c: &Controls) {
    if app.screen == Screen::Cutscene {
        return;
    }
    let line = if app.screen == Screen::Battle && !app.paused {
        tr(app, text::HINT_MOVE).to_string()
    } else if c.keyboard_only() {
        format!(
            "{} {}  ·  {} {}",
            c.key_label(Pad::A),
            tr(app, text::CONFIRM),
            c.key_label(Pad::B),
            tr(app, text::BACK)
        )
    } else {
        tr(app, text::HINT_MENU).to_string()
    };
    gfx::text(&line, view.w / 2.0, view.h - 20.0, 12.0, fade(rgb(art::DIM), 0.9), Align::Center);
}

// ---- Cutscene ----------------------------------------------------------

/// A repeatable 0..1 value for a number, so scenery never flickers.
fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    (x & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// The neon skyline the squadron leaves behind.
fn skyline(view: &View, time: f32) {
    let base = view.h;
    let mut x = -6.0;
    let mut i = 0u32;
    while x < view.w + 6.0 {
        let w = 12.0 + hash(i * 5 + 3) * 20.0;
        let h = 14.0 + hash(i * 9 + 7) * 58.0;
        let accent = match i % 4 {
            0 => art::MAGENTA,
            1 => art::CYAN,
            2 => art::VIOLET,
            _ => art::YELLOW,
        };
        gfx::rect(x, base - h, w, h, fade(rgb(art::INK), 0.94));
        gfx::rect(x, base - h, w, 1.5, fade(rgb(accent), 0.75));
        // A few windows, some of them flickering.
        let lit = 1 + (hash(i * 17 + 11) * 4.0) as u32;
        for k in 0..lit {
            let wx = x + 3.0 + hash(i * 31 + k * 7) * (w - 6.0).max(1.0);
            let wy = base - h + 5.0 + hash(i * 37 + k * 13) * (h - 9.0).max(1.0);
            let blink = 0.35 + 0.35 * (time * (1.5 + hash(i + k) * 3.0) + hash(i * 3 + k)).sin();
            gfx::rect(wx, wy, 1.5, 1.5, fade(rgb(accent), blink));
        }
        x += w + 2.0;
        i += 1;
    }
    // Haze, so the towers sink into the frame instead of sitting on it.
    gfx::grad_v(0.0, base - 70.0, view.w, 70.0, fade(rgb(art::BG), 0.0), fade(rgb(art::BG), 0.85));
}

fn cutscene(app: &App, view: &View) {
    let cx = view.w / 2.0;
    gfx::rect(0.0, 0.0, view.w, view.h, fade(rgb(art::BG), 0.5));
    skyline(view, app.time);

    // The fighter climbs through the frame as the lines come up.
    let y = view.h * 0.80 - (app.cut * 9.0).min(130.0);
    let tint = app.save.flying().color;
    gfx::additive(|| {
        // Air rushing past: the fighter is climbing, not hovering.
        for i in 0..30u32 {
            let sx = hash(i * 13 + 5) * view.w;
            let len = 16.0 + hash(i * 7 + 1) * 46.0;
            let speed = 240.0 + hash(i * 3 + 2) * 320.0;
            let span = view.h + len;
            let sy = (hash(i * 11 + 9) * span + app.time * speed) % span - len;
            let edge = (sx - cx).abs() / (view.w / 2.0);
            let c = if i % 3 == 0 { art::MAGENTA } else { art::CYAN };
            gfx::line(sx, sy, sx, sy + len, 1.0, fade(rgb(c), 0.08 + 0.24 * edge));
        }
        // Pulses spreading out from the fighter.
        for k in 0..3 {
            let t = (app.time * 0.55 + k as f32 / 3.0).fract();
            let r = 26.0 + t * 150.0;
            gfx::ring(cx, y, r, r + 1.5, 0.0, 360.0, fade(rgb(tint), 0.5 * (1.0 - t)));
        }
        gfx::glow(cx, y + 30.0, 120.0, fade(rgb(tint), 0.16));
    });
    art::ship_portrait(app.save.flying(), cx, y, 2.4, app.time);
    let lines = [text::CUT_1, text::CUT_2, text::CUT_3];
    for (i, line) in lines.iter().enumerate() {
        let start = i as f32 * 4.2;
        let a = ((app.cut - start) / 0.8).clamp(0.0, 1.0) * ((start + 4.2 - app.cut) / 0.6).clamp(0.0, 1.0);
        if a > 0.0 {
            gfx::text_wrapped(
                line.get(app.lang),
                cx - 210.0,
                86.0,
                420.0,
                19.0,
                29.0,
                fade(rgb(art::TEXT), a),
                Align::Center,
            );
        }
    }
    gfx::text(tr(app, text::SKIP), view.w - 16.0, view.h - 26.0, 12.0, fade(rgb(art::DIM), 0.85), Align::Right);
}

// ---- Title -------------------------------------------------------------

fn title(app: &App, view: &View) {
    let cx = view.w / 2.0;
    art::logo(cx, 62.0, 50.0, app.time, tr(app, text::TITLE_SUB));
    let items = app.title_items();
    let (bw, bh, gap) = (250.0, 34.0, 8.0);
    let top = 196.0;
    for (i, item) in items.iter().enumerate() {
        let y = top + i as f32 * (bh + gap);
        art::button(cx - bw / 2.0, y, bw, bh, item.label(app.lang), app.cursor == i, item.accent(), 16.0);
    }
    let y = view.h - 58.0;
    let shards = format!("{}  {}", tr(app, text::SHARDS), app.save.shards);
    gfx::text(&shards, cx - 14.0, y, 13.0, rgb(art::CYAN), Align::Right);
    let best = format!("{}  {}", tr(app, text::BEST), app.save.best_score);
    gfx::text(&best, cx + 14.0, y, 13.0, rgb(art::YELLOW), Align::Left);
    // Which build this is, in the corner: the one thing a player can read
    // back when a fix seems not to have arrived.
    gfx::text(&format!("v{}", version()), view.w - 8.0, view.h - 16.0, 10.0, rgb(art::DIM), Align::Right);
}

/// The version the package was built as.
fn version() -> &'static str {
    option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

// ---- Hangar ------------------------------------------------------------

fn hangar(app: &App, view: &View) {
    let (bx, bw) = (box_x(view), box_w(view));
    gfx::text(tr(app, text::HANGAR), bx, 14.0, 22.0, rgb(art::TEXT), Align::Left);
    let shards = format!("{}  {}", tr(app, text::SHARDS), app.save.shards);
    gfx::text(&shards, bx + bw, 18.0, 15.0, rgb(art::CYAN), Align::Right);

    // The fighter on show.
    let ship = &data::SHIPS[app.hangar_ship.min(data::SHIPS.len() - 1)];
    let on_ship = app.cursor == 0;
    art::panel(bx, 44.0, bw, 170.0, if on_ship { art::CYAN } else { art::EDGE }, 1.0);
    art::ship_portrait(ship, bx + 72.0, 124.0, 2.5, app.time);
    // A dot for each fighter, so the carousel's position reads at a glance.
    for i in 0..data::SHIPS.len() {
        let x = bx + 72.0 - (data::SHIPS.len() as f32 - 1.0) * 4.5 + i as f32 * 9.0;
        let c = if i == app.hangar_ship { rgb(ship.color) } else { fade(rgb(art::EDGE), 0.9) };
        gfx::circle(x, 196.0, if i == app.hangar_ship { 3.0 } else { 2.0 }, c);
    }
    let tx = bx + 148.0;
    let tw = bw - 148.0 - 14.0;
    gfx::text(ship.name.get(app.lang), tx, 54.0, 22.0, rgb(ship.color), Align::Left);
    let status = if app.save.ship == ship.id {
        FLYING
    } else if app.save.owns(ship.id) {
        OWNED
    } else if ship.price > 0 {
        Text::new("", "")
    } else {
        UNLOCK_BY
    };
    if !status.zh.is_empty() {
        let color = if app.save.ship == ship.id { art::GREEN } else { art::DIM };
        gfx::text(status.get(app.lang), bx + bw - 14.0, 58.0, 12.0, rgb(color), Align::Right);
    } else {
        let price = format!("{}  {}", tr(app, text::COST), ship.price);
        let color = if app.save.shards >= ship.price { art::CYAN } else { art::RED };
        gfx::text(&price, bx + bw - 14.0, 58.0, 13.0, rgb(color), Align::Right);
    }
    gfx::text_wrapped(ship.blurb.get(app.lang), tx, 84.0, tw, 12.0, 16.0, rgb(art::DIM), Align::Left);
    let stats = [
        (text::STAT_SPEED, ship.speed / 230.0, art::CYAN),
        (text::STAT_ARMOR, (ship.hull as f32 + ship.shield as f32) / 8.0, art::GREEN),
        (text::STAT_POWER, ship.power / 1.5, art::ORANGE),
        (text::STAT_BOMBS, ship.bombs as f32 / 4.0, art::YELLOW),
    ];
    let bar_w = (tw - 62.0).max(40.0);
    for (i, (label, t, color)) in stats.iter().enumerate() {
        let y = 122.0 + i as f32 * 15.0;
        gfx::text(label.get(app.lang), tx, y, 11.0, rgb(art::DIM), Align::Left);
        art::bar(tx + 58.0, y + 3.0, bar_w, 7.0, *t, *color, art::INK);
    }
    let ability = format!("{}  {}", tr(app, text::ABILITY), ship.trait_.name().get(app.lang));
    gfx::text(&ability, tx, 190.0, 12.0, rgb(art::MAGENTA), Align::Left);

    // The talents.
    let ty = 222.0;
    art::panel(bx, ty, bw, 196.0, if !on_ship { art::MAGENTA } else { art::EDGE }, 1.0);
    gfx::text(tr(app, text::TALENTS), bx + 12.0, ty + 8.0, 14.0, rgb(art::MAGENTA), Align::Left);
    let show_desc = bw >= 470.0;
    for (i, talent) in data::TALENTS.iter().enumerate() {
        let y = ty + 32.0 + i as f32 * 18.0;
        let level = app.save.talent_level(talent.id);
        let sel = app.cursor == i + 1;
        if sel {
            gfx::rrect(bx + 6.0, y - 2.0, bw - 12.0, 17.0, 4.0, fade(rgb(art::MAGENTA), 0.2));
        }
        let col = if sel { rgb(0xFFFFFF) } else { rgb(art::TEXT) };
        gfx::text(talent.name.get(app.lang), bx + 14.0, y, 12.0, col, Align::Left);
        if show_desc {
            gfx::text(talent.desc.get(app.lang), bx + 132.0, y, 11.0, fade(rgb(art::DIM), 0.9), Align::Left);
        }
        let pips_w = talent.max as f32 * 8.0;
        art::pips(bx + bw - 96.0 - pips_w, y + 3.0, level as i32, talent.max as i32, art::MAGENTA, 6.0, 2.0);
        match data::talent_cost(talent, level) {
            Some(cost) => {
                let color = if cost <= app.save.shards { art::CYAN } else { art::RED };
                gfx::text(&cost.to_string(), bx + bw - 14.0, y, 12.0, rgb(color), Align::Right);
            }
            None => {
                gfx::text(tr(app, text::MAXED), bx + bw - 14.0, y, 11.0, rgb(art::GREEN), Align::Right);
            }
        }
    }
}

// ---- Sector map --------------------------------------------------------

/// One stage on the map.
fn node(app: &App, x: f32, y: f32, stage: u32, boss: bool, accent: u32) {
    let cleared = stage <= app.save.cleared;
    let current = stage == app.next_stage();
    let r = if boss { 11.0 } else { 7.0 };
    if cleared {
        gfx::circle(x, y, r, rgb(accent));
        gfx::ring(x, y, r, r + 2.0, 0.0, 360.0, fade(rgb(0xFFFFFF), 0.6));
    } else if current {
        let pulse = 0.5 + 0.5 * (app.time * 5.0).sin();
        gfx::light(x, y, r * 3.2, fade(rgb(accent), 0.25 + 0.3 * pulse));
        gfx::circle(x, y, r * 0.55, rgb(0xFFFFFF));
        gfx::ring(x, y, r, r + 2.0, 0.0, 360.0, rgb(0xFFFFFF));
    } else {
        gfx::ring(x, y, r - 1.6, r, 0.0, 360.0, fade(rgb(art::EDGE), 0.9));
    }
}

fn map(app: &App, view: &View) {
    let (bx, bw) = (box_x(view), box_w(view));
    let next = app.next_stage();
    let sector = Sector::of(next);
    let head = format!("{} {}  ·  {}", tr(app, text::SECTOR), sector.number(), sector.name().get(app.lang));
    gfx::text(&head, bx, 14.0, 20.0, rgb(sector.accent()), Align::Left);
    gfx::text(sector.blurb().get(app.lang), bx, 42.0, 12.0, rgb(art::DIM), Align::Left);

    let x0 = bx + 122.0;
    let step = ((bw - 122.0 - 16.0) / 8.0).min(52.0);
    for s in 0..4u32 {
        let y = 74.0 + s as f32 * 46.0;
        let sec = Sector::ALL[s as usize];
        let active = sec == sector;
        let label = format!("{}  {}", sec.number(), sec.name().get(app.lang));
        gfx::text(&label, bx, y - 5.0, 12.0, rgb(if active { sec.accent() } else { art::DIM }), Align::Left);
        for i in 0..levels::SECTOR_LEN {
            let stage = s * levels::SECTOR_LEN + i + 1;
            let x = x0 + i as f32 * step + step / 2.0;
            node(app, x, y + 2.0, stage, stage % levels::BOSS_EVERY == 0, sec.accent());
        }
    }
    let y = 74.0 + 4.0 * 46.0;
    gfx::text(tr(app, text::FINAL_BOSS), bx, y - 5.0, 12.0, rgb(art::VIOLET), Align::Left);
    node(app, x0 + step / 2.0, y + 2.0, levels::FINAL_STAGE, true, art::VIOLET);

    let cx = view.w / 2.0;
    let (bw2, bh) = (230.0, 32.0);
    art::button(cx - bw2 / 2.0, 300.0, bw2, bh, tr(app, text::LAUNCH), app.cursor == 0, art::CYAN, 15.0);
    art::button(cx - bw2 / 2.0, 340.0, bw2, bh, tr(app, text::RIFT_ENTER), app.cursor == 1, art::VIOLET, 15.0);
    let desc = if app.cursor == 0 {
        if next >= levels::FINAL_STAGE {
            tr(app, text::FINAL_BOSS).to_string()
        } else {
            format!("{} {}  ·  {}", tr(app, text::STAGE), next, sector.name().get(app.lang))
        }
    } else {
        tr(app, text::RIFT_DESC).to_string()
    };
    gfx::text(&desc, cx, 386.0, 12.0, rgb(art::DIM), Align::Center);
    if app.save.cleared >= levels::FINAL_STAGE {
        gfx::text(tr(app, text::CLEARED), cx, 408.0, 13.0, rgb(art::GREEN), Align::Center);
    }
}

// ---- Battle ------------------------------------------------------------

fn battle(app: &App, view: &View) {
    let Some(b) = &app.battle else { return };
    field(app, view, b);
    if view.fx >= 84.0 {
        hud_left(app, view, b);
        hud_right(app, view, b);
    } else {
        hud_compact(app, view, b);
    }
    banners(app, view, b);
    if app.paused {
        pause(app, view);
    }
}

/// Everything on the playfield, in playfield coordinates.
fn field(app: &App, view: &View, b: &Battle) {
    let (ox, oy) = (view.fx, view.fy);
    // Nothing on the field may spill into the margins beside it.
    gfx::clip_field(view);
    for p in &b.pickups {
        art::pickup(ox + p.x, oy + p.y, p.loot, p.age);
    }
    for s in &b.shots {
        art::shot(s.gun, ox + s.x, oy + s.y, s.vx, s.vy, s.crit, s.side);
    }
    for e in &b.enemies {
        art::enemy(e.kind, ox + e.x, oy + e.y, e.spin, (e.flash * 8.0).clamp(0.0, 1.0), e.shielded);
    }
    if let Some(boss) = &b.boss {
        let flash = (boss.flash * 8.0).clamp(0.0, 1.0);
        art::boss(ox + boss.x, oy + boss.y, boss.radius, boss.spin, flash, boss.phase, b.stage.sector.accent(), b.time);
    }
    let p = &b.player;
    if p.alive {
        // Blink while untouchable, so a hit reads as a hit.
        let blink = p.invuln > 0.0 && ((b.time * 14.0) as i32 % 2 == 0);
        if !blink {
            let thrust = 0.6 + 0.4 * (b.time * 11.0).sin();
            art::ship(b.run.ship, ox + p.x, oy + p.y, 1.0, thrust, (p.invuln * 2.0).clamp(0.0, 1.0));
        }
        // The hit box, so the player can see exactly what must be dodged.
        gfx::ring(
            ox + p.x,
            oy + p.y,
            PLAYER_RADIUS - 0.6,
            PLAYER_RADIUS + 0.5,
            0.0,
            360.0,
            fade(rgb(0xFFFFFF), 0.8),
        );
    }
    for bl in &b.bullets {
        art::bullet(bl.kind, ox + bl.x, oy + bl.y, bl.radius, bl.age);
    }
    app.fx.draw(ox, oy);
    // Every light on the field in one additive pass, then the field ends.
    gfx::flush_lights();
    gfx::unclip();
}

fn hud_left(app: &App, view: &View, b: &Battle) {
    let x = 12.0;
    let w = (view.fx - 24.0).max(40.0);
    let p = &b.player;
    let ship = b.run.ship;
    gfx::text(ship.name.get(app.lang), x, 16.0, 16.0, rgb(ship.color), Align::Left);

    gfx::text(tr(app, text::HULL), x, 46.0, 11.0, rgb(art::DIM), Align::Left);
    art::pips(x, 62.0, p.hull, b.stats.max_hull, art::GREEN, 10.0, 3.0);
    gfx::text(tr(app, text::SHIELD), x, 84.0, 11.0, rgb(art::DIM), Align::Left);
    art::pips(x, 100.0, p.shield, b.stats.max_shield, art::CYAN, 10.0, 3.0);
    gfx::text(tr(app, text::BOMB), x, 122.0, 11.0, rgb(art::DIM), Align::Left);
    art::pips(x, 138.0, p.bombs, b.stats.max_bombs, art::ORANGE, 10.0, 3.0);
    if p.bombs < b.stats.max_bombs {
        art::bar(x, 154.0, w.min(110.0), 5.0, p.bomb_charge, art::YELLOW, art::INK);
    }

    // The four module slots.
    for (i, m) in b.run.modules.iter().enumerate() {
        let slot = data::Slot::ALL[i];
        let sy = 182.0 + i as f32 * 28.0;
        let color = m.map_or(art::EDGE, |m| m.rarity.color());
        art::slot_icon(slot, x + 7.0, sy + 8.0, color);
        let label = m.map_or(tr(app, NONE), |m| m.module().name.get(app.lang));
        gfx::text(label, x + 20.0, sy, 11.0, rgb(if m.is_some() { art::TEXT } else { art::EDGE }), Align::Left);
        if let Some(m) = m {
            art::pips(x + 20.0, sy + 15.0, m.level as i32, m.rarity.levels() as i32, m.rarity.color(), 5.0, 2.0);
        }
    }
}

fn hud_right(app: &App, view: &View, b: &Battle) {
    let x = view.fx + gfx::FIELD_W + 12.0;
    let w = (view.w - x - 12.0).max(40.0);
    let accent = b.stage.sector.accent();
    let title = if b.run.endless {
        format!("{} {}", tr(app, text::ENDLESS_WAVE), b.run.wave)
    } else if b.stage.kind == Kind::Rift {
        tr(app, text::RIFT).to_string()
    } else if b.stage.kind == Kind::Final {
        tr(app, text::FINAL_BOSS).to_string()
    } else {
        let within = (b.run.stage.saturating_sub(1)) % levels::SECTOR_LEN + 1;
        format!("{} {}-{}", tr(app, text::SECTOR), b.stage.sector.number(), within)
    };
    gfx::text(&title, x, 16.0, 14.0, rgb(accent), Align::Left);
    gfx::text(b.stage.sector.name().get(app.lang), x, 36.0, 11.0, rgb(art::DIM), Align::Left);

    gfx::text(tr(app, text::SCORE), x, 66.0, 11.0, rgb(art::DIM), Align::Left);
    gfx::text(&b.run.score.to_string(), x, 80.0, 20.0, rgb(art::TEXT), Align::Left);

    if b.combo > 1 {
        gfx::text(tr(app, text::COMBO), x, 114.0, 11.0, rgb(art::DIM), Align::Left);
        gfx::text(&format!("x{}", b.combo), x, 128.0, 18.0, rgb(art::YELLOW), Align::Left);
        let hold = 3.0 * b.stats.combo_hold;
        art::bar(x, 152.0, w.min(110.0), 4.0, b.combo_timer / hold, art::YELLOW, art::INK);
    }

    gfx::text(tr(app, text::SHARDS), x, 174.0, 11.0, rgb(art::DIM), Align::Left);
    gfx::text(&b.run.shards.to_string(), x, 188.0, 16.0, rgb(art::CYAN), Align::Left);

    if b.limit > 0.0 {
        gfx::text(tr(app, text::RIFT_TIMER), x, 220.0, 11.0, rgb(art::DIM), Align::Left);
        let color = if b.limit < 10.0 { art::RED } else { art::VIOLET };
        gfx::text(&format!("{:.1}", b.limit), x, 234.0, 20.0, rgb(color), Align::Left);
    }
}

/// The HUD when the window is too narrow for side panels.
fn hud_compact(app: &App, view: &View, b: &Battle) {
    let x = view.fx + 8.0;
    let p = &b.player;
    art::pips(x, 8.0, p.hull, b.stats.max_hull, art::GREEN, 8.0, 2.0);
    art::pips(x, 20.0, p.shield, b.stats.max_shield, art::CYAN, 8.0, 2.0);
    art::pips(x, 32.0, p.bombs, b.stats.max_bombs, art::ORANGE, 8.0, 2.0);
    let right = view.fx + gfx::FIELD_W - 8.0;
    gfx::text(&b.run.score.to_string(), right, 8.0, 14.0, rgb(art::TEXT), Align::Right);
    if b.combo > 1 {
        gfx::text(&format!("x{}", b.combo), right, 26.0, 13.0, rgb(art::YELLOW), Align::Right);
    }
    let _ = app;
}

fn banners(app: &App, view: &View, b: &Battle) {
    let cx = view.fx + gfx::FIELD_W / 2.0;
    match b.phase {
        Phase::Ready => {
            gfx::text_glow(tr(app, text::GET_READY), cx, 196.0, 30.0, rgb(0xFFFFFF), fade(rgb(art::CYAN), 0.9), Align::Center);
        }
        Phase::Fight if b.stage_time < 0.8 => {
            gfx::text_glow(tr(app, text::GO), cx, 196.0, 34.0, rgb(0xFFFFFF), fade(rgb(art::YELLOW), 0.9), Align::Center);
        }
        Phase::Clear => {
            let s = if matches!(b.stage.kind, Kind::Boss | Kind::Final) { tr(app, text::BOSS_DOWN) } else { tr(app, text::STAGE_CLEAR) };
            gfx::text_glow(s, cx, 196.0, 28.0, rgb(0xFFFFFF), fade(rgb(art::GREEN), 0.9), Align::Center);
        }
        _ => {}
    }
    if let Some(boss) = &b.boss {
        if boss.entering {
            let a = 0.55 + 0.45 * (b.time * 8.0).sin();
            gfx::text_glow(
                tr(app, text::WARNING),
                cx,
                150.0,
                17.0,
                fade(rgb(art::RED), a),
                fade(rgb(0x000000), 0.85),
                Align::Center,
            );
        }
        let x = view.fx + 20.0;
        let w = gfx::FIELD_W - 40.0;
        gfx::text(boss.name.get(app.lang), x, 8.0, 12.0, rgb(art::TEXT), Align::Left);
        art::bar(x, 25.0, w, 8.0, boss.hp / boss.max_hp, b.stage.sector.accent(), art::INK);
    }
}

fn pause(app: &App, view: &View) {
    gfx::rect(0.0, 0.0, view.w, view.h, fade(rgb(art::BG), 0.74));
    let cx = view.w / 2.0;
    gfx::text_glow(tr(app, text::PAUSED), cx, 150.0, 30.0, rgb(0xFFFFFF), fade(rgb(art::MAGENTA), 0.9), Align::Center);
    art::button(cx - 110.0, 210.0, 220.0, 34.0, tr(app, text::RESUME), app.cursor == 0, art::CYAN, 15.0);
    art::button(cx - 110.0, 252.0, 220.0, 34.0, tr(app, text::QUIT_RUN), app.cursor == 1, art::RED, 15.0);
    // The number a slow device can be judged by, without leaving the fight.
    if app.fps > 0.0 {
        let (sw, sh) = gfx::screen_size();
        let line = format!("{:.0} fps · {:.0} ms · {sw}x{sh}", app.fps, 1000.0 / app.fps.max(1.0));
        gfx::text(&line, cx, 302.0, 11.0, fade(rgb(art::DIM), 0.9), Align::Center);
    }
}

// ---- Upgrades and loot -------------------------------------------------

fn upgrade(app: &App, view: &View) {
    let cx = view.w / 2.0;
    gfx::text_glow(tr(app, text::PICK_UPGRADE), cx, 38.0, 24.0, rgb(0xFFFFFF), fade(rgb(art::CYAN), 0.9), Align::Center);
    let n = app.choices.len();
    let (cw, ch, gap) = (168.0, 156.0, 14.0);
    let total = n as f32 * cw + n.saturating_sub(1) as f32 * gap;
    let x0 = cx - total / 2.0;
    for (i, id) in app.choices.iter().enumerate() {
        let Some(u) = data::upgrade_by_id(id) else { continue };
        let x = x0 + i as f32 * (cw + gap);
        let y = 146.0;
        let sel = app.cursor == i;
        art::panel(x, y, cw, ch, if sel { art::YELLOW } else { art::EDGE }, 1.0);
        gfx::text(u.name.get(app.lang), x + cw / 2.0, y + 14.0, 16.0, rgb(if sel { 0xFFFFFF } else { art::TEXT }), Align::Center);
        gfx::text_wrapped(u.desc.get(app.lang), x + 14.0, y + 48.0, cw - 28.0, 13.0, 19.0, rgb(art::DIM), Align::Center);
        let level = app.run.as_ref().map_or(0, |r| r.upgrade_level(u.id));
        let pw = u.max as f32 * 9.0;
        art::pips(x + cw / 2.0 - pw / 2.0, y + ch - 40.0, level as i32, u.max as i32, art::YELLOW, 7.0, 2.0);
        gfx::text(&format!("{}/{}", level, u.max), x + cw / 2.0, y + ch - 26.0, 11.0, rgb(art::DIM), Align::Center);
    }
}

fn loot(app: &App, view: &View) {
    let Some(found) = app.loot.first().copied() else { return };
    let cx = view.w / 2.0;
    gfx::text_glow(tr(app, text::LOOT), cx, 46.0, 24.0, rgb(0xFFFFFF), fade(rgb(art::MAGENTA), 0.9), Align::Center);
    let module = found.module();
    let color = found.rarity.color();
    let (cw, ch) = (310.0, 172.0);
    let x = cx - cw / 2.0;
    let y = 118.0;
    art::panel(x, y, cw, ch, color, 1.0);
    art::slot_icon(module.slot, x + 24.0, y + 24.0, color);
    gfx::text(found.rarity.name().get(app.lang), cx, y + 12.0, 12.0, rgb(color), Align::Center);
    gfx::text(module.name.get(app.lang), cx, y + 32.0, 22.0, rgb(0xFFFFFF), Align::Center);
    gfx::text(module.slot.name().get(app.lang), cx, y + 64.0, 12.0, rgb(art::DIM), Align::Center);
    gfx::text(module.desc.get(app.lang), cx, y + 90.0, 14.0, rgb(art::TEXT), Align::Center);
    gfx::text(&effect_text(found), cx, y + 116.0, 15.0, rgb(color), Align::Center);
    let current = app.run.as_ref().and_then(|r| r.in_slot(module.slot));
    let fitted = match current {
        Some(c) => format!("{}: {} · {}", tr(app, text::EQUIP), c.module().name.get(app.lang), c.rarity.name().get(app.lang)),
        None => format!("{}: {}", tr(app, text::EQUIP), tr(app, NONE)),
    };
    gfx::text(&fitted, cx, y + 150.0, 12.0, rgb(art::DIM), Align::Center);
    if app.loot.len() > 1 {
        gfx::text(&format!("+{}", app.loot.len() - 1), x + cw - 16.0, y + 12.0, 12.0, rgb(art::DIM), Align::Right);
    }
    art::button(cx - 150.0, 314.0, 142.0, 34.0, tr(app, text::EQUIP), app.cursor == 0, color, 15.0);
    art::button(cx + 8.0, 314.0, 142.0, 34.0, tr(app, text::KEEP), app.cursor == 1, art::EDGE, 15.0);
}

// ---- Result ------------------------------------------------------------

fn result(app: &App, view: &View) {
    let Some(r) = &app.result else { return };
    let cx = view.w / 2.0;
    let (title, accent) = match r.outcome {
        Outcome::Victory => (tr(app, text::VICTORY), art::GREEN),
        Outcome::Defeat => (tr(app, text::DEFEAT), art::RED),
        Outcome::Retreat => (tr(app, text::RETREAT), art::ORANGE),
    };
    gfx::text_glow(title, cx, 36.0, 30.0, rgb(0xFFFFFF), fade(rgb(accent), 0.9), Align::Center);
    let (bx, bw) = (box_x(view), box_w(view));
    art::panel(bx, 88.0, bw, 174.0, accent, 1.0);
    let where_to = if r.wave > 0 {
        format!("{} {}", tr(app, text::ENDLESS_WAVE), r.wave)
    } else {
        format!("{} {}", tr(app, text::STAGE), r.stage)
    };
    let rows = [
        (tr(app, text::SCORE).to_string(), r.score.to_string()),
        (tr(app, text::SHARDS_EARNED).to_string(), format!("+{}", r.shards)),
        (tr(app, KILLS).to_string(), r.kills.to_string()),
        (tr(app, text::TIME).to_string(), format_time(r.time)),
        (tr(app, REACHED).to_string(), where_to),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = 108.0 + i as f32 * 30.0;
        gfx::text(k, bx + 24.0, y, 14.0, rgb(art::DIM), Align::Left);
        gfx::text(v, bx + bw - 24.0, y, 17.0, rgb(art::TEXT), Align::Right);
    }
    if r.new_best {
        gfx::text(tr(app, text::NEW_BEST), cx, 278.0, 16.0, rgb(art::YELLOW), Align::Center);
    }
    if !r.unlocked.is_empty() {
        let names: Vec<&str> = r
            .unlocked
            .iter()
            .filter_map(|id| data::ship_by_id(id))
            .map(|s| s.name.get(app.lang))
            .collect();
        let line = format!("{}: {}", tr(app, UNLOCKED), names.join(" · "));
        gfx::text(&line, cx, 302.0, 13.0, rgb(art::GREEN), Align::Center);
    }
    art::button(cx - 110.0, 336.0, 220.0, 34.0, tr(app, text::NEXT), true, accent, 15.0);
}

// ---- Settings ----------------------------------------------------------

fn settings(app: &App, view: &View, c: &Controls) {
    let cx = view.w / 2.0;
    gfx::text_glow(tr(app, text::SETTINGS), cx, 28.0, 26.0, rgb(0xFFFFFF), fade(rgb(art::VIOLET), 0.9), Align::Center);
    let (bx, bw) = (box_x(view), box_w(view));
    art::panel(bx, 70.0, bw, 232.0, art::VIOLET, 1.0);
    for (i, item) in SettingsItem::ALL.iter().enumerate() {
        let y = 86.0 + i as f32 * 32.0;
        let sel = app.cursor == i;
        if sel {
            gfx::rrect(bx + 8.0, y - 5.0, bw - 16.0, 28.0, 6.0, fade(rgb(art::VIOLET), 0.22));
        }
        let label = match item {
            SettingsItem::Language => tr(app, text::LANGUAGE),
            SettingsItem::Music => tr(app, text::MUSIC),
            SettingsItem::Sfx => tr(app, text::SFX),
            SettingsItem::Shake => tr(app, text::SHAKE),
            SettingsItem::Quality => tr(app, text::QUALITY),
            SettingsItem::Reset => tr(app, text::RESET_SAVE),
            SettingsItem::Back => tr(app, text::BACK),
        };
        gfx::text(label, bx + 24.0, y, 15.0, rgb(if sel { 0xFFFFFF } else { art::TEXT }), Align::Left);
        match item {
            SettingsItem::Language => {
                let v = if app.lang == Lang::Zh { tr(app, text::LANGUAGE_ZH) } else { tr(app, text::LANGUAGE_EN) };
                gfx::text(v, bx + bw - 24.0, y, 15.0, rgb(art::CYAN), Align::Right);
            }
            SettingsItem::Music => art::bar(bx + bw - 174.0, y + 5.0, 150.0, 10.0, app.save.music, art::MAGENTA, art::INK),
            SettingsItem::Sfx => art::bar(bx + bw - 174.0, y + 5.0, 150.0, 10.0, app.save.sfx, art::CYAN, art::INK),
            SettingsItem::Shake => {
                let v = if app.save.shake { tr(app, text::ON) } else { tr(app, text::OFF) };
                gfx::text(v, bx + bw - 24.0, y, 15.0, rgb(if app.save.shake { art::GREEN } else { art::DIM }), Align::Right);
            }
            SettingsItem::Quality => {
                let (v, c) = match app.save.quality {
                    1 => (tr(app, text::Q_HIGH), art::GREEN),
                    2 => (tr(app, text::Q_MEDIUM), art::YELLOW),
                    3 => (tr(app, text::Q_LOW), art::DIM),
                    _ => (tr(app, text::Q_AUTO), art::CYAN),
                };
                gfx::text(v, bx + bw - 24.0, y, 15.0, rgb(c), Align::Right);
            }
            _ => {}
        }
    }
    // What the game is actually managing, so a slow device can be told
    // apart from a slow setting.
    let level = match gfx::quality() {
        gfx::HIGH => tr(app, text::Q_HIGH),
        gfx::MEDIUM => tr(app, text::Q_MEDIUM),
        _ => tr(app, text::Q_LOW),
    };
    let line = if app.fps > 0.0 {
        let (sw, sh) = gfx::screen_size();
        format!(
            "{:.0} fps · {:.0} ms · {} {} · {sw}x{sh}",
            app.fps,
            1000.0 / app.fps.max(1.0),
            tr(app, text::QUALITY),
            level
        )
    } else {
        format!("{} {}", tr(app, text::QUALITY), level)
    };
    // A device that reports one press twice says so here, which is the number
    // to ask for when a menu will not stay put.
    let line = if c.dupes() > 0 { format!("{line} · {} {}", tr(app, text::DUPES), c.dupes()) } else { line };
    gfx::text(&line, cx, 308.0, 12.0, rgb(art::DIM), Align::Center);
    if app.confirm_reset {
        art::panel(cx - 160.0, 330.0, 320.0, 74.0, art::RED, 1.0);
        gfx::text(tr(app, text::RESET_ASK), cx, 344.0, 15.0, rgb(0xFFFFFF), Align::Center);
        let line = format!(
            "{} {}  ·  {} {}",
            c.key_label(Pad::A),
            tr(app, text::CONFIRM),
            c.key_label(Pad::B),
            tr(app, text::CANCEL)
        );
        gfx::text(&line, cx, 374.0, 12.0, rgb(art::DIM), Align::Center);
    }
}
