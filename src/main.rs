//! Neon Skies · 霓虹空战: a neon bullet-hell roguelite for Gizlet OS. Thread
//! a fighter through 33 stages of bullet-hell, stack weapon modules, and
//! break the final core.
//!
//! Environment:
//! - `GIZLET_SAVE_DIR`: where progress is kept (`./save` otherwise).
//! - `GIZLET_LANG`: `en` for English; Simplified Chinese otherwise.
//! - `GIZLET_SWAP_AB=1`: swap the A and B buttons.
//! - `NEON_SKIES_WINDOW=WxH`: the desktop window size (default 1280x960).
//! - `NEON_SKIES_MUTE=1`: start without sound.
//! - `NEON_SKIES_CAPTURE=FILE.png` with `NEON_SKIES_SCENE` (`cutscene`,
//!   `title`, `hangar`, `map`, `combat`, `boss`, `rift`, `upgrade`, `loot`,
//!   `result`, `settings`, and the Store art `icon`, `cover`, `pattern`)
//!   and `NEON_SKIES_LANG`: render one frame of that scene to a PNG and exit.

mod app;
mod art;
mod audio;
mod data;
mod fx;
mod game;
mod gfx;
mod input;
mod levels;
mod rng;
mod save;
mod screens;
mod store;
mod text;

use app::App;
use raylib_sys::{self as ffi, ConfigFlags as F};
use std::ffi::CString;

/// Without a window system: raylib's DRM platform on the whole panel.
const KMS: bool = cfg!(feature = "gizlet-os");

fn env_size(name: &str) -> Option<(i32, i32)> {
    let v = std::env::var(name).ok()?;
    let (w, h) = v.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        let version = option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        println!("neon-skies {version}");
        return;
    }
    let capture = std::env::var("NEON_SKIES_CAPTURE").ok();
    // A frame budget: run the scene for N frames as fast as it can go and
    // report where the time went. Nothing draws to a visible window.
    let bench: Option<u32> = std::env::var("NEON_SKIES_BENCH").ok().and_then(|v| v.parse().ok());
    let (w, h) = if KMS { (0, 0) } else { env_size("NEON_SKIES_WINDOW").unwrap_or((1280, 960)) };
    let env_flag = |name: &str| std::env::var(name).is_ok_and(|v| v != "0");
    let mut flags = F::FLAG_VSYNC_HINT as u32;
    if !KMS {
        // Multisampling and the display's own pixel density cost pixels
        // quickly on a small screen, so either can be turned off.
        if env_flag("NEON_SKIES_MSAA") {
            flags |= F::FLAG_MSAA_4X_HINT as u32;
        }
        if !env_flag("NEON_SKIES_NO_HIGHDPI") {
            flags |= F::FLAG_WINDOW_HIGHDPI as u32;
        }
        flags |= F::FLAG_WINDOW_RESIZABLE as u32;
    }
    // A benchmark normally draws to no window with the cap off, so it times
    // the work itself; `NEON_SKIES_BENCH_VSYNC=1` keeps the real present and
    // cap, so it times what a player gets.
    let real_present = std::env::var("NEON_SKIES_BENCH_VSYNC").is_ok_and(|v| v == "1");
    if capture.is_some() || (bench.is_some() && !real_present) {
        flags |= F::FLAG_WINDOW_HIDDEN as u32;
    }
    if bench.is_some() && !real_present {
        flags &= !(F::FLAG_VSYNC_HINT as u32);
    }
    unsafe {
        ffi::SetTraceLogLevel(if KMS { ffi::TraceLogLevel::LOG_INFO } else { ffi::TraceLogLevel::LOG_ERROR } as i32);
        ffi::SetConfigFlags(flags);
        ffi::InitWindow(w, h, c"Neon Skies · 霓虹空战".as_ptr());
        if !ffi::IsWindowReady() {
            eprintln!("neon-skies: the display could not be opened");
            std::process::exit(1);
        }
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(if bench.is_some() && !real_present { 0 } else { 60 });
        if !KMS {
            ffi::SetWindowMinSize(360, 240);
        }
        // Lights and dots become textures, so they cost one quad each.
        gfx::init();
    }

    // The Store's pattern tile needs no game around it: it is drawn into a
    // transparent frame buffer and exported straight away, because window
    // pixels are always opaque.
    let store_scene = capture
        .as_ref()
        .and_then(|_| std::env::var("NEON_SKIES_SCENE").ok())
        .filter(|name| store::is_scene(name));
    if let (Some(path), Some("pattern")) = (capture.as_deref(), store_scene.as_deref()) {
        let (tw, th) = unsafe { (ffi::GetScreenWidth(), ffi::GetScreenHeight()) };
        store::write_tile(path, tw.max(1), th.max(1));
        unsafe { ffi::CloseWindow() };
        return;
    }

    // Sound is a bonus: a device without audio still plays, and a
    // screenshot never opens the device at all.
    let audio = if capture.is_some()
        || (bench.is_some() && !std::env::var("NEON_SKIES_BENCH_AUDIO").is_ok_and(|v| v == "1"))
        || std::env::var("NEON_SKIES_MUTE").is_ok_and(|v| v == "1")
    {
        audio::Audio::silent()
    } else {
        audio::Audio::new()
    };
    // A screenshot starts from a clean save in a scratch folder, so posing
    // a scene never touches the player's own progress.
    let save = match (&capture, &bench) {
        (Some(_), _) | (_, Some(_)) => save::Save::in_dir(std::env::temp_dir().join("neon-skies-capture")),
        _ => save::Save::load(),
    };

    let mut controls = input::Controls::new();
    let mut app = App::new(save, audio);
    let mut frames_left = capture.as_ref().map(|_| if store_scene.is_some() { 4 } else { setup_capture(&mut app) });
    // NEON_SKIES_QUALITY=0|1|2 pins the drawing budget, to compare them.
    if let Some(q) = std::env::var("NEON_SKIES_QUALITY").ok().and_then(|v| v.parse::<u8>().ok()) {
        gfx::set_quality(q);
    }
    // The real loop can be started in a scene, for measuring a session
    // nobody is playing: same audio, same present, same save.
    if capture.is_none() && bench.is_none() {
        if let Ok(scene) = std::env::var("NEON_SKIES_POSE") {
            app.pose(&scene);
        }
    }
    if let Some(frames) = bench {
        app.pose(&std::env::var("NEON_SKIES_SCENE").unwrap_or_else(|_| "combat".into()));
        budget(&mut app, &mut controls, frames, store_scene.as_deref());
        unsafe { ffi::CloseWindow() };
        return;
    }

    // NEON_SKIES_FPS_LOG=1 reports the frame rate once a second and
    // NEON_SKIES_QUIT_AFTER=seconds ends a session on its own, so a real
    // session can be measured with no one at the controls.
    let fps_log = std::env::var("NEON_SKIES_FPS_LOG").is_ok_and(|v| v == "1");
    let quit_after: Option<f64> = std::env::var("NEON_SKIES_QUIT_AFTER").ok().and_then(|v| v.parse().ok());
    let (mut span, mut count) = (0.0f32, 0u32);
    let start = unsafe { ffi::GetTime() };
    while !unsafe { ffi::WindowShouldClose() } {
        let frame = if capture.is_some() { 1.0 / 60.0 } else { unsafe { ffi::GetFrameTime() } };
        let dt = frame.min(0.1);
        let view = gfx::begin_frame();
        let now = unsafe { ffi::GetTime() } - start;
        controls.poll(now, dt);
        // A capture only draws: advancing the game would let the posed
        // battle move on, and a hit would blink the fighter out of the shot.
        if capture.is_none() {
            app.watch_frame(frame);
            // The game steps in fixed slices, so a slow frame still covers
            // the time it took: the fighter flies as far in a 20 fps frame
            // as in three 60 fps ones, and nothing tunnels through anything.
            // The catch-up is bounded: a frame that has already taken 40 ms
            // gets one slice and drops the rest, rather than spending four
            // more slices and making the next frame later still.
            let mut left = frame.min(0.25);
            let cap = if frame > 0.04 { 1 } else { 4 };
            let mut steps = 0;
            while left > 1e-4 && steps < cap {
                let step = left.min(1.0 / 60.0);
                // Only the first slice acts on this frame's presses: running
                // the menu once per catch-up slice let one tap move the focus
                // three or four rows on a device that cannot hold 60 fps.
                controls.slice(steps == 0);
                app.update(step, &controls);
                left -= step;
                steps += 1;
            }
        }
        let shake = app.fx.offset();
        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(gfx::rgb(art::BG));
            ffi::BeginMode2D(gfx::camera(view, shake));
        }
        match &store_scene {
            Some(scene) => store::draw(&view, scene, now as f32),
            None => screens::draw(&app, &view, &controls),
        }
        unsafe { ffi::EndMode2D() };
        gfx::letterbox(view, gfx::rgb(art::BG));
        if fps_log {
            span += dt;
            count += 1;
            if span >= 1.0 {
                eprintln!("fps {:5.1}   {:.2} ms a frame", count as f32 / span, span / count as f32 * 1000.0);
                span = 0.0;
                count = 0;
            }
        }
        if quit_after.is_some_and(|t| unsafe { ffi::GetTime() } - start >= t) {
            break;
        }
        if let (Some(path), Some(n)) = (&capture, &mut frames_left) {
            *n -= 1;
            if *n == 0 {
                unsafe {
                    ffi::rlDrawRenderBatchActive();
                    let image = ffi::LoadImageFromScreen();
                    if let Ok(c) = CString::new(path.as_str()) {
                        ffi::ExportImage(image, c.as_ptr());
                    }
                    ffi::UnloadImage(image);
                    ffi::EndDrawing();
                }
                break;
            }
        }
        unsafe { ffi::EndDrawing() };
    }
    unsafe { ffi::CloseWindow() };
}

/// Runs the scene for `frames` frames with no cap and reports where each
/// frame's time went, in milliseconds: the update, the game's own drawing,
/// and the buffer swap. The 95th percentile is what a player feels as a
/// stutter, so it is reported next to the average.
fn budget(app: &mut App, controls: &mut input::Controls, frames: u32, store_scene: Option<&str>) {
    let start = unsafe { ffi::GetTime() };
    let (mut update, mut draw, mut swap, mut whole) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut calls = Vec::new();
    let mut passes = Vec::new();
    for i in 0..frames {
        let now = unsafe { ffi::GetTime() } - start;
        let dt = 1.0 / 60.0;
        let a = unsafe { ffi::GetTime() };
        let view = gfx::begin_frame();
        controls.poll(now, dt);
        let b = unsafe { ffi::GetTime() };
        app.update(dt, controls);
        let c = unsafe { ffi::GetTime() };
        gfx::reset_draws();
        let shake = app.fx.offset();
        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(gfx::rgb(art::BG));
            ffi::BeginMode2D(gfx::camera(view, shake));
        }
        match store_scene {
            Some(scene) => store::draw(&view, scene, now as f32),
            None => screens::draw(app, &view, controls),
        }
        unsafe { ffi::EndMode2D() };
        gfx::letterbox(view, gfx::rgb(art::BG));
        let d = unsafe { ffi::GetTime() };
        unsafe { ffi::EndDrawing() };
        let e = unsafe { ffi::GetTime() };
        // The first frames load the text atlases and settle the scene.
        if i >= 10 {
            update.push((b - a) as f32 * 1000.0);
            draw.push((d - c) as f32 * 1000.0);
            swap.push((e - d) as f32 * 1000.0);
            whole.push((e - a) as f32 * 1000.0);
            calls.push(gfx::draws());
            passes.push(gfx::passes());
        }
    }
    let stats = |name: &str, mut v: Vec<f32>| {
        if v.is_empty() {
            return;
        }
        v.sort_by(|x, y| x.partial_cmp(y).unwrap());
        let avg = v.iter().sum::<f32>() / v.len() as f32;
        let p95 = v[(v.len() as f32 * 0.95) as usize % v.len()];
        println!("{name:<6} avg {avg:6.2} ms   p95 {p95:6.2} ms   max {:6.2} ms", v[v.len() - 1]);
    };
    println!("--- {frames} frames of {:?} ---", app.screen);
    stats("input", update.clone());
    stats("update", update);
    stats("draw", draw);
    stats("swap", swap);
    stats("frame", whole.clone());
    let avg = whole.iter().sum::<f32>() / whole.len().max(1) as f32;
    println!("fps {:.0}   draw calls avg {:.0}  max {}", 1000.0 / avg.max(0.01),
        calls.iter().sum::<u32>() as f32 / calls.len().max(1) as f32,
        calls.iter().copied().max().unwrap_or(0));
    println!("blend passes avg {:.1}  max {}", 
        passes.iter().sum::<u32>() as f32 / passes.len().max(1) as f32,
        passes.iter().copied().max().unwrap_or(0));
}

/// Puts the app in the scene a capture asks for. Returns the frames to
/// draw first, so the text atlases have settled before the shot.
fn setup_capture(app: &mut App) -> u32 {
    let scene = std::env::var("NEON_SKIES_SCENE").unwrap_or_else(|_| "combat".into());
    if let Some(lang) = std::env::var("NEON_SKIES_LANG").ok().and_then(|v| text::Lang::parse(&v)) {
        app.save.lang = Some(lang);
        app.lang = lang;
    }
    app.pose(&scene);
    4
}
