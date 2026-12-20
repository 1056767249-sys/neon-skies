//! Every screen the game shows, drawn from the app's state: the cutscene,
//! the menus, the hangar, the sector map, the battle with its HUD, the
//! upgrade and loot screens, the result and the settings.
//!
//! Everything is laid out in logical units: 480 tall, and as wide as the
//! window's shape allows. The battle's HUD sits in the margins beside the
//! playfield when there is room, and folds onto the field when there is not.
//!
//! The type is deliberately large: on a 640x480 or a 1024x600 handheld the
//! canvas is the same height, so a bigger design is the only way the words
//! stay readable. Seven options, a title and a footer still have to fit on
//! one screen, which is why the rows grow less than the text does.

use crate::app::{App, ChallengeItem, Outcome, Screen, SettingsItem};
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
const TALENT_HINT: Text = Text::new("永久生效，换战机也保留", "Permanent: kept across fighters");

/// A screen title.
const H1: f32 = 44.0;
/// The name of a card or a row of emphasis.
const H2: f32 = 36.0;
/// Ordinary text, and the size the interface was enlarged to.
const BODY: f32 = 34.0;
/// Descriptions and secondary values.
const SMALL: f32 = 28.0;
/// Footnotes, hints and the version.
const TINY: f32 = 22.0;
/// One option's height. Seven of them plus a title and a footer are the most
/// that fit on the 480-line canvas.
const ROW: f32 = 46.0;

fn tr(app: &App, t: Text) -> &'static str {
    t.get(app.lang)
}

/// The width of the menus' column, and where it starts.
fn box_w(view: &View) -> f32 {
    (view.w - 20.0).min(700.0)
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
        Screen::Challenge => challenge(app, view),
        Screen::Codex => codex(app, view),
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
    let w = gfx::measure(msg, SMALL) + 44.0;
    let x = view.w / 2.0 - w / 2.0;
    art::panel(x, 6.0, w, 44.0, art::YELLOW, a);
    gfx::text(msg, view.w / 2.0, 15.0, SMALL, fade(rgb(art::TEXT), a), Align::Center);
}

/// The line at the bottom that says what the buttons do.
fn hint(app: &App, view: &View, c: &Controls) {
    if app.screen == Screen::Cutscene {
        return;
    }
    // The hangar has no room for nine descriptions; the one under the focus
    // takes the hint's place instead.
    if app.screen == Screen::Hangar && app.cursor > 0 {
        if let Some(t) = data::TALENTS.get(app.cursor - 1) {
            gfx::text(t.desc.get(app.lang), view.w / 2.0, view.h - 32.0, SMALL, rgb(art::TEXT), Align::Center);
            return;
        }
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
    gfx::text(&line, view.w / 2.0, view.h - 32.0, TINY, fade(rgb(art::DIM), 0.9), Align::Center);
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
    let y = view.h * 0.82 - (app.cut * 9.0).min(120.0);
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
    art::ship_portrait(app.save.flying(), cx, y, 2.8, app.time);
    let lines = [text::CUT_1, text::CUT_2, text::CUT_3];
    for (i, line) in lines.iter().enumerate() {
        let start = i as f32 * 4.2;
        let a = ((app.cut - start) / 0.8).clamp(0.0, 1.0) * ((start + 4.2 - app.cut) / 0.6).clamp(0.0, 1.0);
        if a > 0.0 {
            let w = (view.w - 80.0).min(560.0);
            gfx::text_wrapped(
                line.get(app.lang),
                cx - w / 2.0,
                56.0,
                w,
                BODY,
                44.0,
                fade(rgb(art::TEXT), a),
                Align::Center,
            );
        }
    }
    gfx::text(tr(app, text::SKIP), view.w - 16.0, view.h - 30.0, TINY, fade(rgb(art::DIM), 0.85), Align::Right);
}

// ---- Title -------------------------------------------------------------

fn title(app: &App, view: &View) {
    let cx = view.w / 2.0;
    let items = app.title_items();
    let n = items.len() as f32;

    // Three fixed bands: the logo at the top, the button hint pinned to the
    // bottom edge and the shard/best readout just above it. Whatever sits
    // between them is shared out among the menu rows, so six options fit at
    // 640x480 without the readout landing on the hint or the last button.
    let logo_size = (view.h * 0.09).clamp(34.0, 46.0);
    let logo_y = (view.h * 0.05).max(12.0);
    let logo_bottom = logo_y + logo_size * 1.62;
    let hint_y = view.h - 32.0;
    let footer_y = hint_y - 8.0 - SMALL;
    let band_top = logo_bottom + 14.0;
    let band_bottom = footer_y - 10.0;
    let gap = 6.0;
    let bh = ((band_bottom - band_top - (n - 1.0).max(0.0) * gap) / n).clamp(36.0, ROW);
    let total = n * bh + (n - 1.0).max(0.0) * gap;
    let top = band_top + ((band_bottom - band_top) - total).max(0.0) / 2.0;

    art::logo(cx, logo_y, logo_size, app.time, tr(app, text::TITLE_SUB));
    let bw = (view.w - 60.0).min(480.0);
    for (i, item) in items.iter().enumerate() {
        let y = top + i as f32 * (bh + gap);
        art::button(cx - bw / 2.0, y, bw, bh, item.label(app.lang), app.cursor == i, item.accent(), BODY);
    }
    let shards = format!("{}  {}", tr(app, text::SHARDS), app.save.shards);
    gfx::text(&shards, cx - 10.0, footer_y, SMALL, rgb(art::CYAN), Align::Right);
    let best = format!("{}  {}", tr(app, text::BEST), app.save.best_score);
    gfx::text(&best, cx + 10.0, footer_y, SMALL, rgb(art::YELLOW), Align::Left);
    // Which build this is, in the corner: the one thing a player can read
    // back when a fix seems not to have arrived.
    gfx::text(&format!("v{}", version()), view.w - 8.0, view.h - 18.0, TINY, rgb(art::DIM), Align::Right);
}

/// The version the package was built as.
fn version() -> &'static str {
    option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

// ---- Hangar ------------------------------------------------------------

fn hangar(app: &App, view: &View) {
    let (bx, bw) = (box_x(view), box_w(view));
    gfx::text(tr(app, text::HANGAR), bx, 2.0, H1, rgb(art::TEXT), Align::Left);
    let shards = format!("{}  {}", tr(app, text::SHARDS), app.save.shards);
    gfx::text(&shards, bx + bw, 12.0, BODY, rgb(art::CYAN), Align::Right);

    // The fighter on show.
    let ship = &data::SHIPS[app.hangar_ship.min(data::SHIPS.len() - 1)];
    let on_ship = app.cursor == 0;
    art::panel(bx, 50.0, bw, 182.0, if on_ship { art::CYAN } else { art::EDGE }, 1.0);
    art::ship_portrait(ship, bx + 82.0, 124.0, 2.4, app.time);
    // A dot for each fighter, so the carousel's position reads at a glance.
    // The spacing tightens as the roster grows so the row stays inside the
    // portrait's column.
    let step = (120.0 / (data::SHIPS.len().max(2) - 1) as f32).min(8.0);
    let half = step * (data::SHIPS.len() as f32 - 1.0) / 2.0;
    for i in 0..data::SHIPS.len() {
        let x = bx + 82.0 - half + i as f32 * step;
        let c = if i == app.hangar_ship { rgb(ship.color) } else { fade(rgb(art::EDGE), 0.9) };
        gfx::circle(x, 223.0, if i == app.hangar_ship { 3.2 } else { 2.2 }, c);
    }
    let tx = bx + 164.0;
    let tw = bw - 164.0 - 16.0;
    gfx::text(ship.name.get(app.lang), tx, 52.0, H2, rgb(ship.color), Align::Left);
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
        gfx::text(status.get(app.lang), bx + bw - 16.0, 58.0, SMALL, rgb(color), Align::Right);
    } else {
        let price = format!("{}  {}", tr(app, text::COST), ship.price);
        let color = if app.save.shards >= ship.price { art::CYAN } else { art::RED };
        gfx::text(&price, bx + bw - 16.0, 58.0, SMALL, rgb(color), Align::Right);
    }
    gfx::text_wrapped(ship.blurb.get(app.lang), tx, 90.0, tw, SMALL, 28.0, rgb(art::DIM), Align::Left);
    let stats = [
        (text::STAT_SPEED, ship.speed / 230.0, art::CYAN),
        (text::STAT_ARMOR, (ship.hull as f32 + ship.shield as f32) / 8.0, art::GREEN),
        (text::STAT_POWER, ship.power / 1.5, art::ORANGE),
        (text::STAT_BOMBS, ship.bombs as f32 / 4.0, art::YELLOW),
    ];
    let bar_w = (tw / 2.0 - 92.0).max(36.0);
    for (i, (label, t, color)) in stats.iter().enumerate() {
        let col = (i % 2) as f32;
        let x = tx + col * (tw / 2.0);
        let y = 148.0 + (i / 2) as f32 * 23.0;
        gfx::text(label.get(app.lang), x, y, TINY, rgb(art::DIM), Align::Left);
        art::bar(x + 78.0, y + 7.0, bar_w, 7.0, *t, *color, art::INK);
    }
    let ability = format!("{}  {}", tr(app, text::ABILITY), ship.trait_.name().get(app.lang));
    gfx::text(&ability, tx, 194.0, SMALL, rgb(art::MAGENTA), Align::Left);

    // The permanent talents, in two columns so all nine fit at this size.
    let ty = 238.0;
    art::panel(bx, ty, bw, 206.0, if !on_ship { art::MAGENTA } else { art::EDGE }, 1.0);
    gfx::text(tr(app, text::TALENTS), bx + 14.0, ty + 2.0, H2, rgb(art::MAGENTA), Align::Left);
    let hint = if app.lang == Lang::Zh { TALENT_HINT.zh } else { TALENT_HINT.en };
    gfx::text(hint, bx + bw - 14.0, ty + 12.0, TINY, fade(rgb(art::DIM), 0.9), Align::Right);
    let col_w = (bw - 20.0) / 2.0;
    for (i, talent) in data::TALENTS.iter().enumerate() {
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        let x = bx + 10.0 + col * col_w;
        let y = ty + 42.0 + row * 32.0;
        let level = app.save.talent_level(talent.id);
        let sel = app.cursor == i + 1;
        if sel {
            gfx::rrect(x, y - 3.0, col_w - 8.0, 30.0, 6.0, fade(rgb(art::MAGENTA), 0.22));
        }
        gfx::text(talent.name.get(app.lang), x + 8.0, y, SMALL, rgb(if sel { 0xFFFFFF } else { art::TEXT }), Align::Left);
        let pw = talent.max as f32 * 6.0 + (talent.max as f32 - 1.0) * 1.5;
        let price_w = match data::talent_cost(talent, level) {
            Some(cost) => {
                let s = cost.to_string();
                let color = if cost <= app.save.shards { art::CYAN } else { art::RED };
                gfx::text(&s, x + col_w - 16.0, y, SMALL, rgb(color), Align::Right)
            }
            None => gfx::text(tr(app, text::MAXED), x + col_w - 16.0, y, TINY, rgb(art::GREEN), Align::Right),
        };
        // The pips sit just left of the price, using its measured width so
        // long labels and four-digit costs never collide.
        let pips_x = (x + col_w - 16.0 - price_w - 8.0 - pw).max(x + 8.0);
        art::pips(pips_x, y + 11.0, level as i32, talent.max as i32, art::MAGENTA, 6.0, 1.5);
    }
}

// ---- Sector map --------------------------------------------------------

/// One stage on the map.
fn node(app: &App, x: f32, y: f32, stage: u32, boss: bool, accent: u32) {
    let cleared = stage <= app.save.cleared;
    let current = stage == app.next_stage();
    let r = if boss { 14.0 } else { 10.0 };
    if cleared {
        gfx::circle(x, y, r, rgb(accent));
        gfx::ring(x, y, r, r + 2.0, 0.0, 360.0, fade(rgb(0xFFFFFF), 0.6));
    } else if current {
        let pulse = 0.5 + 0.5 * (app.time * 5.0).sin();
        gfx::light(x, y, r * 3.2, fade(rgb(accent), 0.25 + 0.3 * pulse));
        gfx::circle(x, y, r * 0.55, rgb(0xFFFFFF));
        gfx::ring(x, y, r, r + 2.0, 0.0, 360.0, rgb(0xFFFFFF));
    } else {
        gfx::ring(x, y, r - 2.0, r, 0.0, 360.0, fade(rgb(art::EDGE), 0.9));
    }
}

fn map(app: &App, view: &View) {
    let (bx, bw) = (box_x(view), box_w(view));
    let next = app.next_stage();
    let sector = Sector::of(next);
    let head = format!("{} {}  ·  {}", tr(app, text::SECTOR), sector.number(), sector.name().get(app.lang));
    gfx::text(&head, bx, 2.0, H1, rgb(sector.accent()), Align::Left);
    gfx::text(sector.blurb().get(app.lang), bx, 54.0, SMALL, rgb(art::DIM), Align::Left);

    let x0 = bx + 168.0;
    let step = ((bw - 168.0 - 16.0) / 8.0).min(64.0);
    for s in 0..4u32 {
        let y = 92.0 + s as f32 * 46.0;
        let sec = Sector::ALL[s as usize];
        let active = sec == sector;
        let label = format!("{}  {}", sec.number(), sec.name().get(app.lang));
        gfx::text(&label, bx, y - 8.0, SMALL, rgb(if active { sec.accent() } else { art::DIM }), Align::Left);
        for i in 0..levels::SECTOR_LEN {
            let stage = s * levels::SECTOR_LEN + i + 1;
            let x = x0 + i as f32 * step + step / 2.0;
            node(app, x, y + 6.0, stage, stage % levels::BOSS_EVERY == 0, sec.accent());
        }
    }
    let y = 92.0 + 4.0 * 46.0;
    gfx::text(tr(app, text::FINAL_BOSS), bx, y - 8.0, SMALL, rgb(art::VIOLET), Align::Left);
    node(app, x0 + step / 2.0, y + 6.0, levels::FINAL_STAGE, true, art::VIOLET);

    let cx = view.w / 2.0;
    let (bw2, bh) = ((view.w - 80.0).min(340.0), ROW);
    art::button(cx - bw2 / 2.0, 300.0, bw2, bh, tr(app, text::LAUNCH), app.cursor == 0, art::CYAN, BODY);
    let second = 300.0 + bh + 8.0;
    art::button(cx - bw2 / 2.0, second, bw2, bh, tr(app, text::RIFT_ENTER), app.cursor == 1, art::VIOLET, BODY);
    let mut desc = if app.cursor == 0 {
        if next >= levels::FINAL_STAGE {
            tr(app, text::FINAL_BOSS).to_string()
        } else {
            format!("{} {}  ·  {}", tr(app, text::STAGE), next, sector.name().get(app.lang))
        }
    } else {
        tr(app, text::RIFT_DESC).to_string()
    };
    if app.save.cleared >= levels::FINAL_STAGE {
        desc = format!("{desc}  ·  {}", tr(app, text::CLEARED));
    }
    gfx::text(&desc, cx, second + bh + 8.0, TINY, rgb(art::DIM), Align::Center);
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
        art::enemy(e.kind, ox + e.x, oy + e.y, e.spin, (e.flash * 8.0).clamp(0.0, 1.0), e.shielded, e.elite);
    }
    if let Some(boss) = &b.boss {
        let flash = (boss.flash * 8.0).clamp(0.0, 1.0);
        let shape = b.stage.sector.number() + if b.stage.kind == Kind::Final { 4 } else { 0 };
        art::boss(ox + boss.x, oy + boss.y, boss.radius, boss.spin, flash, boss.phase, b.stage.sector.accent(), b.time, shape);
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
    gfx::text(ship.name.get(app.lang), x, 10.0, H2, rgb(ship.color), Align::Left);

    gfx::text(tr(app, text::HULL), x, 58.0, TINY, rgb(art::DIM), Align::Left);
    art::pips(x, 84.0, p.hull, b.stats.max_hull, art::GREEN, 14.0, 3.0);
    gfx::text(tr(app, text::SHIELD), x, 110.0, TINY, rgb(art::DIM), Align::Left);
    art::pips(x, 136.0, p.shield, b.stats.max_shield, art::CYAN, 14.0, 3.0);
    gfx::text(tr(app, text::BOMB), x, 162.0, TINY, rgb(art::DIM), Align::Left);
    art::pips(x, 188.0, p.bombs, b.stats.max_bombs, art::ORANGE, 14.0, 3.0);
    if p.bombs < b.stats.max_bombs {
        art::bar(x, 210.0, w.min(150.0), 6.0, p.bomb_charge, art::YELLOW, art::INK);
    }

    // The four module slots.
    for (i, m) in b.run.modules.iter().enumerate() {
        let slot = data::Slot::ALL[i];
        let sy = 236.0 + i as f32 * 52.0;
        let color = m.map_or(art::EDGE, |m| m.rarity.color());
        art::slot_icon(slot, x + 9.0, sy + 12.0, color);
        let label = m.map_or(tr(app, NONE), |m| m.module().name.get(app.lang));
        gfx::text(label, x + 26.0, sy, SMALL, rgb(if m.is_some() { art::TEXT } else { art::EDGE }), Align::Left);
        if let Some(m) = m {
            art::pips(x + 26.0, sy + 28.0, m.level as i32, m.rarity.levels() as i32, m.rarity.color(), 8.0, 2.0);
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
    gfx::text(&title, x, 10.0, H2, rgb(accent), Align::Left);
    gfx::text(b.stage.sector.name().get(app.lang), x, 52.0, SMALL, rgb(art::DIM), Align::Left);

    gfx::text(tr(app, text::SCORE), x, 88.0, TINY, rgb(art::DIM), Align::Left);
    gfx::text(&b.run.score.to_string(), x, 108.0, H1, rgb(art::TEXT), Align::Left);

    if b.combo > 1 {
        gfx::text(tr(app, text::COMBO), x, 164.0, TINY, rgb(art::DIM), Align::Left);
        gfx::text(&format!("x{}", b.combo), x, 182.0, H2, rgb(art::YELLOW), Align::Left);
        let hold = 3.0 * b.stats.combo_hold;
        art::bar(x, 214.0, w.min(150.0), 6.0, b.combo_timer / hold, art::YELLOW, art::INK);
    }

    gfx::text(tr(app, text::SHARDS), x, 232.0, TINY, rgb(art::DIM), Align::Left);
    gfx::text(&b.run.shards.to_string(), x, 250.0, H2, rgb(art::CYAN), Align::Left);

    if b.limit > 0.0 {
        gfx::text(tr(app, text::RIFT_TIMER), x, 296.0, TINY, rgb(art::DIM), Align::Left);
        let color = if b.limit < 10.0 { art::RED } else { art::VIOLET };
        gfx::text(&format!("{:.1}", b.limit), x, 316.0, H1, rgb(color), Align::Left);
    }
}

/// The HUD when the window is too narrow for side panels.
fn hud_compact(app: &App, view: &View, b: &Battle) {
    let x = view.fx + 8.0;
    let p = &b.player;
    art::pips(x, 8.0, p.hull, b.stats.max_hull, art::GREEN, 12.0, 3.0);
    art::pips(x, 28.0, p.shield, b.stats.max_shield, art::CYAN, 12.0, 3.0);
    art::pips(x, 48.0, p.bombs, b.stats.max_bombs, art::ORANGE, 12.0, 3.0);
    let right = view.fx + gfx::FIELD_W - 8.0;
    gfx::text(&b.run.score.to_string(), right, 8.0, SMALL, rgb(art::TEXT), Align::Right);
    if b.combo > 1 {
        gfx::text(&format!("x{}", b.combo), right, 38.0, SMALL, rgb(art::YELLOW), Align::Right);
    }
    let _ = app;
}

fn banners(app: &App, view: &View, b: &Battle) {
    let cx = view.fx + gfx::FIELD_W / 2.0;
    match b.phase {
        Phase::Ready => {
            gfx::text_glow(tr(app, text::GET_READY), cx, 180.0, 44.0, rgb(0xFFFFFF), fade(rgb(art::CYAN), 0.9), Align::Center);
        }
        Phase::Fight if b.stage_time < 0.8 => {
            gfx::text_glow(tr(app, text::GO), cx, 178.0, 52.0, rgb(0xFFFFFF), fade(rgb(art::YELLOW), 0.9), Align::Center);
        }
        Phase::Clear => {
            let s = if matches!(b.stage.kind, Kind::Boss | Kind::Final) { tr(app, text::BOSS_DOWN) } else { tr(app, text::STAGE_CLEAR) };
            gfx::text_glow(s, cx, 180.0, 40.0, rgb(0xFFFFFF), fade(rgb(art::GREEN), 0.9), Align::Center);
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
                26.0,
                fade(rgb(art::RED), a),
                fade(rgb(0x000000), 0.85),
                Align::Center,
            );
        }
        let x = view.fx + 16.0;
        let w = gfx::FIELD_W - 32.0;
        gfx::text(boss.name.get(app.lang), x, 4.0, TINY, rgb(art::TEXT), Align::Left);
        art::bar(x, 30.0, w, 10.0, boss.hp / boss.max_hp, b.stage.sector.accent(), art::INK);
    }
}

fn pause(app: &App, view: &View) {
    gfx::rect(0.0, 0.0, view.w, view.h, fade(rgb(art::BG), 0.78));
    let cx = view.w / 2.0;
    gfx::text_glow(tr(app, text::PAUSED), cx, 120.0, H1, rgb(0xFFFFFF), fade(rgb(art::MAGENTA), 0.9), Align::Center);
    let bw = (view.w - 100.0).min(360.0);
    art::button(cx - bw / 2.0, 200.0, bw, ROW, tr(app, text::RESUME), app.cursor == 0, art::CYAN, BODY);
    art::button(cx - bw / 2.0, 200.0 + ROW + 10.0, bw, ROW, tr(app, text::QUIT_RUN), app.cursor == 1, art::RED, BODY);
    // The number a slow device can be judged by, without leaving the fight.
    if app.fps > 0.0 {
        let (sw, sh) = gfx::screen_size();
        let line = format!("{:.0} fps · {:.0} ms · {sw}x{sh}", app.fps, 1000.0 / app.fps.max(1.0));
        gfx::text(&line, cx, 380.0, SMALL, fade(rgb(art::DIM), 0.9), Align::Center);
    }
}

// ---- Upgrades and loot -------------------------------------------------

fn upgrade(app: &App, view: &View) {
    let cx = view.w / 2.0;
    gfx::text_glow(tr(app, text::PICK_UPGRADE), cx, 16.0, H1, rgb(0xFFFFFF), fade(rgb(art::CYAN), 0.9), Align::Center);
    let n = app.choices.len().max(1);
    let gap = 12.0;
    let total = (view.w - 32.0).min(700.0);
    let cw = (total - gap * (n as f32 - 1.0)) / n as f32;
    let x0 = cx - total / 2.0;
    let (y, ch) = (80.0, 326.0);
    for (i, id) in app.choices.iter().enumerate() {
        let Some(u) = data::upgrade_by_id(id) else { continue };
        let x = x0 + i as f32 * (cw + gap);
        let sel = app.cursor == i;
        art::panel(x, y, cw, ch, if sel { art::YELLOW } else { art::EDGE }, 1.0);
        gfx::text(u.name.get(app.lang), x + cw / 2.0, y + 18.0, BODY, rgb(if sel { 0xFFFFFF } else { art::TEXT }), Align::Center);
        gfx::text_wrapped(u.desc.get(app.lang), x + 14.0, y + 70.0, cw - 28.0, SMALL, 36.0, rgb(art::DIM), Align::Center);
        let level = app.run.as_ref().map_or(0, |r| r.upgrade_level(u.id));
        let pw = u.max as f32 * 13.0;
        art::pips(x + cw / 2.0 - pw / 2.0, y + ch - 70.0, level as i32, u.max as i32, art::YELLOW, 11.0, 2.0);
        gfx::text(&format!("{}/{}", level, u.max), x + cw / 2.0, y + ch - 44.0, TINY, rgb(art::DIM), Align::Center);
    }
}

fn loot(app: &App, view: &View) {
    let Some(found) = app.loot.first().copied() else { return };
    let cx = view.w / 2.0;
    gfx::text_glow(tr(app, text::LOOT), cx, 16.0, H1, rgb(0xFFFFFF), fade(rgb(art::MAGENTA), 0.9), Align::Center);
    let module = found.module();
    let color = found.rarity.color();
    let cw = (view.w - 40.0).min(560.0);
    let ch = 268.0;
    let x = cx - cw / 2.0;
    let y = 78.0;
    art::panel(x, y, cw, ch, color, 1.0);
    art::slot_icon(module.slot, x + 34.0, y + 34.0, color);
    gfx::text(found.rarity.name().get(app.lang), cx, y + 18.0, SMALL, rgb(color), Align::Center);
    gfx::text(module.name.get(app.lang), cx, y + 52.0, H1, rgb(0xFFFFFF), Align::Center);
    gfx::text(module.slot.name().get(app.lang), cx, y + 108.0, SMALL, rgb(art::DIM), Align::Center);
    gfx::text(module.desc.get(app.lang), cx, y + 146.0, BODY, rgb(art::TEXT), Align::Center);
    gfx::text(&effect_text(found), cx, y + 196.0, H2, rgb(color), Align::Center);
    let current = app.run.as_ref().and_then(|r| r.in_slot(module.slot));
    let fitted = match current {
        Some(c) => format!("{}: {} · {}", tr(app, text::EQUIP), c.module().name.get(app.lang), c.rarity.name().get(app.lang)),
        None => format!("{}: {}", tr(app, text::EQUIP), tr(app, NONE)),
    };
    gfx::text(&fitted, cx, y + 250.0, TINY, rgb(art::DIM), Align::Center);
    if app.loot.len() > 1 {
        gfx::text(&format!("+{}", app.loot.len() - 1), x + cw - 18.0, y + 16.0, SMALL, rgb(art::DIM), Align::Right);
    }
    let bw = (cw - 20.0) / 2.0;
    art::button(cx - bw - 6.0, 366.0, bw, ROW, tr(app, text::EQUIP), app.cursor == 0, color, BODY);
    art::button(cx + 6.0, 366.0, bw, ROW, tr(app, text::KEEP), app.cursor == 1, art::EDGE, BODY);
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
    gfx::text_glow(title, cx, 14.0, H1, rgb(0xFFFFFF), fade(rgb(accent), 0.9), Align::Center);
    let (bx, bw) = (box_x(view), box_w(view));
    let (py, ph) = (72.0, 262.0);
    art::panel(bx, py, bw, ph, accent, 1.0);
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
        let y = py + 18.0 + i as f32 * 48.0;
        gfx::text(k, bx + 24.0, y, SMALL, rgb(art::DIM), Align::Left);
        gfx::text(v, bx + bw - 24.0, y, BODY, rgb(art::TEXT), Align::Right);
    }
    let mut y = py + ph + 8.0;
    if r.new_best {
        gfx::text(tr(app, text::NEW_BEST), cx, y - 4.0, BODY, rgb(art::YELLOW), Align::Center);
        y += 38.0;
    }
    if !r.unlocked.is_empty() {
        let names: Vec<&str> = r
            .unlocked
            .iter()
            .filter_map(|id| data::ship_by_id(id))
            .map(|s| s.name.get(app.lang))
            .collect();
        let line = format!("{}: {}", tr(app, UNLOCKED), names.join(" · "));
        gfx::text(&line, cx, y, SMALL, rgb(art::GREEN), Align::Center);
    }
    let bw2 = (view.w - 100.0).min(360.0);
    art::button(cx - bw2 / 2.0, 382.0, bw2, ROW, tr(app, text::NEXT), true, accent, BODY);
}

// ---- Challenges --------------------------------------------------------

fn challenge(app: &App, view: &View) {
    let cx = view.w / 2.0;
    gfx::text_glow(tr(app, text::CHALLENGE), cx, 2.0, H1, rgb(0xFFFFFF), fade(rgb(art::YELLOW), 0.9), Align::Center);
    gfx::text(tr(app, text::CHALLENGE_SUB), cx, 48.0, SMALL, rgb(art::DIM), Align::Center);
    let (bx, bw) = (box_x(view), box_w(view));
    let top = 84.0;
    for (i, item) in ChallengeItem::ALL.iter().enumerate() {
        let y = top + i as f32 * ROW;
        let focused = app.cursor == i;
        let accent = match item {
            ChallengeItem::BossRush => art::MAGENTA,
            ChallengeItem::Daily => art::CYAN,
            ChallengeItem::Abyss => art::RED,
            ChallengeItem::Ascension => art::YELLOW,
            ChallengeItem::Codex => art::VIOLET,
            ChallengeItem::Back => art::DIM,
        };
        let mut label = item.label(app.lang).to_string();
        if *item == ChallengeItem::Ascension {
            label = format!("{}  {} {}", label, tr(app, text::TIER), app.save.ascension);
        }
        art::button(bx, y, bw, ROW - 4.0, &label, focused, accent, BODY);
    }
    // Under the list, clear of the last button and the records line.
    if app.cursor == 3 {
        gfx::text(tr(app, text::ASCENSION_HINT), cx, top + 6.0 * ROW + 4.0, TINY, rgb(art::DIM), Align::Center);
    }
    // Records along the foot of the panel.
    let y = view.h - 60.0;
    let rush = format!("{} {}", tr(app, text::BEST_RUSH), app.save.best_rush);
    let daily = format!("{} {}", tr(app, text::BEST_DAILY), app.save.best_daily);
    gfx::text(&rush, cx - 8.0, y, TINY, rgb(art::MAGENTA), Align::Right);
    gfx::text(&daily, cx + 8.0, y, TINY, rgb(art::CYAN), Align::Left);
}

// ---- Codex -------------------------------------------------------------

fn codex(app: &App, view: &View) {
    let cx = view.w / 2.0;
    let found = app.save.codex_count();
    let sub = format!("{}  {}/32", tr(app, text::CODEX_SUB), found);
    gfx::text_glow(tr(app, text::CODEX), cx, 2.0, H1, rgb(0xFFFFFF), fade(rgb(art::VIOLET), 0.9), Align::Center);
    gfx::text(&sub, cx, 46.0, SMALL, rgb(art::CYAN), Align::Center);
    let (bx, bw) = (box_x(view), box_w(view));
    art::panel(bx, 78.0, bw, 356.0, art::VIOLET, 1.0);

    // Three pages: enemies, then fighters in two halves (32 bits, 16 each).
    let page = app.cursor.min(2);
    let (title, base) = match page {
        0 => (text::CODEX_ENEMIES, 0u32),
        1 => (text::CODEX_SHIPS, 16u32),
        _ => (text::CODEX_SHIPS, 24u32),
    };
    gfx::text(tr(app, title), bx + 12.0, 90.0, H2, rgb(art::YELLOW), Align::Left);
    let count = if page == 0 { 16 } else { 8 };
    let mut shown = 0usize;
    for i in 0..count {
        let idx = base + i as u32;
        if !app.save.discovered(idx) {
            continue;
        }
        let name = if page == 0 {
            if let Some(e) = levels::Enemy::ALL.get(idx as usize) {
                e.name().get(app.lang)
            } else {
                continue;
            }
        } else if let Some(s) = data::SHIPS.get(idx as usize) {
            s.name.get(app.lang)
        } else {
            continue;
        };
        let col = shown % 2;
        let row = shown / 2;
        let x = bx + 14.0 + col as f32 * (bw - 28.0) / 2.0;
        let y = 138.0 + row as f32 * 34.0;
        gfx::text(name, x, y, SMALL, rgb(art::TEXT), Align::Left);
        shown += 1;
    }
    if shown == 0 {
        gfx::text(tr(app, text::CODEX_UNKNOWN), cx, 200.0, BODY, rgb(art::DIM), Align::Center);
    }
}

// ---- Settings ----------------------------------------------------------

fn settings(app: &App, view: &View, c: &Controls) {
    let cx = view.w / 2.0;
    gfx::text_glow(tr(app, text::SETTINGS), cx, 2.0, H1, rgb(0xFFFFFF), fade(rgb(art::VIOLET), 0.9), Align::Center);
    let (bx, bw) = (box_x(view), box_w(view));
    let panel_y = 56.0;
    art::panel(bx, panel_y, bw, 358.0, art::VIOLET, 1.0);
    for (i, item) in SettingsItem::ALL.iter().enumerate() {
        let y = panel_y + 18.0 + i as f32 * ROW;
        let sel = app.cursor == i;
        if sel {
            gfx::rrect(bx + 10.0, y - 8.0, bw - 20.0, ROW - 4.0, 8.0, fade(rgb(art::VIOLET), 0.24));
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
        gfx::text(label, bx + 26.0, y, BODY, rgb(if sel { 0xFFFFFF } else { art::TEXT }), Align::Left);
        match item {
            SettingsItem::Language => {
                let v = if app.lang == Lang::Zh { tr(app, text::LANGUAGE_ZH) } else { tr(app, text::LANGUAGE_EN) };
                gfx::text(v, bx + bw - 26.0, y, BODY, rgb(art::CYAN), Align::Right);
            }
            SettingsItem::Music => art::bar(bx + bw - 220.0, y + 8.0, 194.0, 14.0, app.save.music, art::MAGENTA, art::INK),
            SettingsItem::Sfx => art::bar(bx + bw - 220.0, y + 8.0, 194.0, 14.0, app.save.sfx, art::CYAN, art::INK),
            SettingsItem::Shake => {
                let v = if app.save.shake { tr(app, text::ON) } else { tr(app, text::OFF) };
                gfx::text(v, bx + bw - 26.0, y, BODY, rgb(if app.save.shake { art::GREEN } else { art::DIM }), Align::Right);
            }
            SettingsItem::Quality => {
                let (v, c) = match app.save.quality {
                    1 => (tr(app, text::Q_HIGH), art::GREEN),
                    2 => (tr(app, text::Q_MEDIUM), art::YELLOW),
                    3 => (tr(app, text::Q_LOW), art::DIM),
                    _ => (tr(app, text::Q_AUTO), art::CYAN),
                };
                gfx::text(v, bx + bw - 26.0, y, BODY, rgb(c), Align::Right);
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
    gfx::text(&line, cx, 426.0, TINY, rgb(art::DIM), Align::Center);
    if app.confirm_reset {
        let bw2 = (view.w - 60.0).min(420.0);
        art::panel(cx - bw2 / 2.0, 300.0, bw2, 140.0, art::RED, 1.0);
        gfx::text(tr(app, text::RESET_ASK), cx, 322.0, BODY, rgb(0xFFFFFF), Align::Center);
        let line = format!(
            "{} {}  ·  {} {}",
            c.key_label(Pad::A),
            tr(app, text::CONFIRM),
            c.key_label(Pad::B),
            tr(app, text::CANCEL)
        );
        gfx::text(&line, cx, 386.0, SMALL, rgb(art::DIM), Align::Center);
    }
}
