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
    let (w, h) = if KMS { (0, 0) } else { env_size("NEON_SKIES_WINDOW").unwrap_or((1280, 960)) };
    let mut flags = F::FLAG_VSYNC_HINT as u32;
    if !KMS {
        flags |= F::FLAG_MSAA_4X_HINT as u32 | F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32;
    }
    if capture.is_some() {
        flags |= F::FLAG_WINDOW_HIDDEN as u32;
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
        ffi::SetTargetFPS(60);
        if !KMS {
            ffi::SetWindowMinSize(360, 240);
        }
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
    let audio = if capture.is_some() || std::env::var("NEON_SKIES_MUTE").is_ok_and(|v| v == "1") {
        audio::Audio::silent()
    } else {
        audio::Audio::new()
    };
    // A screenshot starts from a clean save in a scratch folder, so posing
    // a scene never touches the player's own progress.
    let save = match &capture {
        Some(_) => save::Save::in_dir(std::env::temp_dir().join("neon-skies-capture")),
        None => save::Save::load(),
    };

    let mut controls = input::Controls::new();
    let mut app = App::new(save, audio);
    let mut frames_left = capture.as_ref().map(|_| if store_scene.is_some() { 4 } else { setup_capture(&mut app) });

    let start = unsafe { ffi::GetTime() };
    while !unsafe { ffi::WindowShouldClose() } {
        let dt = if capture.is_some() { 1.0 / 60.0 } else { unsafe { ffi::GetFrameTime() }.min(0.1) };
        let view = gfx::begin_frame();
        let now = unsafe { ffi::GetTime() } - start;
        controls.poll(now, dt);
        // A capture only draws: advancing the game would let the posed
        // battle move on, and a hit would blink the fighter out of the shot.
        if capture.is_none() {
            app.update(dt, &controls);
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
