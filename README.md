# Neon Skies · 霓虹空战

A neon bullet-hell roguelite for Gizlet. You thread one fighter through 33
stages of bullet-hell, stack weapon modules as they drop, spend shards on
permanent talents, and break the final core. It is built for anyone who wants
a tense arcade run on a handheld or on a desktop.

## What is in the first release

- **Campaign**: 32 stages in 4 sectors of 8, a boss at the end of each sector,
  and a final boss: 33 stages in all. Clearing a sector boss moves the
  checkpoint, so a run starts from the sector you reached.
- **Rift rooms**: a timed side dungeon for each sector that pays out weapon
  modules.
- **Endless mode**: available from the title screen; waves grow without
  bound and every third wave brings elites.
- **Pressure**: every campaign stage runs at least eight waves of roughly
  twice the old enemy count, with four extra enemy types and gold-ringed
  elites that pay three times as much.
- **16 fighters**: 3 to start with, the rest unlocked by clearing sectors or
  bought with shards. Each flies its own stealth-airframe silhouette — forward
  canards, canted twin tails, faceted diamond wings, flying wings, tailless
  lambda wings — with its own gun and trait.
- **Imperial fleet**: every enemy is an Imperial silhouette in neon — TIE
  variants (fighter, interceptor, striker, defender, bomber, advanced, twin
  and drone), wedge destroyers, AT-AT and scout walkers, gun emplacements,
  battle stations and a Lambda shuttle. The five bosses are a super Star
  Destroyer, twin battle moons, a ring station, a walker fortress and a
  battle moon with a superlaser dish.
- **Run growth**: 14 upgrades offered three at a time after each stage, and
  16 weapon modules in 4 slots with four rarities and up to five levels.
  Four cross-slot **synergies** wake up when their full set is fitted, adding
  damage, bulk, escorts or critical chance.
- **Permanent growth**: 9 talents bought with shards in the hangar.
- **Post-game challenges**: unlocked after the Core falls — **Boss Rush**
  (four sector bosses back to back), **Daily run** (one seed per calendar
  day for everyone), the **Abyss** (a mirrored, denser campaign), and
  **Ascension** (eight difficulty tiers that toughen hull and fire rate).
- **Codex**: a 32-page discovery log of enemies and fighters, filled as you
  play and completed when the Core falls.
- **Presentation**: an opening cutscene, a title menu, the hangar, the sector
  map, a full-screen battle with an icon-only HUD, and the upgrade, loot,
  result, challenge, codex and settings screens, in Simplified Chinese and
  English. Against a black void, slow neon ribbons, rotating radar arcs and
  drifting data streaks animate behind the fight without extra blend passes.
- **Art and sound**: everything is drawn and synthesized at runtime, so the
  package carries no image or audio files. Every gun, bullet pattern, kill and
  hit has its own sound, over four music tracks.

## Platforms

| Platform | Package | Built where |
| --- | --- | --- |
| Gizlet OS handhelds (R36S, R36MAX2) | `aarch64-unknown-linux-gnu`, `lite` | CI on `ubuntu-24.04-arm`, against Gizlet runtime 1's raylib |
| Windows x64 | `x86_64-pc-windows-msvc`, `full` | CI on `windows-2025` |

macOS is left out of this version, for both Apple silicon and Intel: the code
targets both, but no macOS runner would take the job, so there was no way to
build or check the packages here. They come back when a Mac build host is
available; the two `*-apple-darwin` entries only have to be added back to
`gizlet.toml` and to `.github/workflows/packages.yml`.

There is no web package yet either. The game loop is a plain `while` loop and
emscripten needs `emscripten_set_main_loop` instead, plus a page and a
storage-backed save, so the browser build is the next version's work. The
project check warns about both; that is expected.

## Controls

| Action | Gizlet button | Keyboard |
| --- | --- | --- |
| Move | D-pad or left stick | Arrow keys |
| Fire (hold) | A | Space |
| Nova bomb | B | Backspace |
| Pause | Start | P |
| Confirm / back in menus | A / B | Space / Backspace |

Keys and controller buttons follow the player's own mapping, through
`gizlet-device-input`.

## Commands

Run these from the repository root.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Run the desktop build with keyboard and controller input. |
| `./scripts/dev.sh build` | Build the local executable. |
| `./scripts/dev.sh test` | Run the automated tests; no handheld needed. |
| `./scripts/dev.sh package [TARGET...]` | Build the Gizlet OS package, or the named targets, and write `.gzl` files to `dist/`. |
| `./scripts/dev.sh release` | Build the optimized desktop executable. |
| `./scripts/dev.sh check` | Lint with clippy, warnings as errors. |
| `./scripts/dev.sh capture [ARGS]` | Render one frame of each scene to `.capture/` with the game's own renderer. |

`package` with no target builds `aarch64-unknown-linux-gnu`. It fails with a
clear message for a target the host cannot build.

### Environment

| Variable | Meaning |
| --- | --- |
| `GIZLET_SAVE_DIR` | Where progress is kept (`./save` otherwise). |
| `GIZLET_LANG` | `en` for English; Simplified Chinese otherwise. |
| `GIZLET_SWAP_AB` | `1` swaps A and B, as the Launcher asks. |
| `GIZLET_FONT_DIR` | Where the Runtime's `GizletSans-Bold.ttf` lives, when it has one. |
| `GIZLET_RAYLIB_LIB` | The folder holding Gizlet runtime 1's `libraylib.so`, for the Gizlet OS build. |
| `GIZLET_INPUT_CONFIG` | The player's key and controller mapping, from the desktop Launchers. |
| `NEON_SKIES_WINDOW` | The desktop window size, `WxH` (default `1280x960`). |
| `NEON_SKIES_MUTE` | `1` starts without sound. |
| `NEON_SKIES_CAPTURE`, `NEON_SKIES_SCENE`, `NEON_SKIES_LANG` | Render one frame of a scene to a PNG and exit. |

## Toolchain

Rust 1.88 or newer, with `raylib-sys` 6.0 and `gizlet-device-input` v1.2.0
from `Cargo.lock`.

| Host | Needs |
| --- | --- |
| Windows, desktop build | Rust with the `x86_64-pc-windows-gnu` target, a MinGW-w64 GCC, CMake, Ninja and libclang. This is how the game was developed. |
| Windows, the `x86_64-pc-windows-msvc` package | Visual Studio's C++ tools, CMake and LLVM. |
| Linux, the `aarch64-unknown-linux-gnu` package | zig, the `aarch64-unknown-linux-gnu` Rust target, and `GIZLET_RAYLIB_LIB` from `bazel build --config=r36s //runtime:raylib`. |
| macOS, both macOS packages | Xcode's command line tools, CMake, and both `*-apple-darwin` Rust targets. |

`scripts/local-env.sh`, when it exists, is sourced by every script and holds
one machine's own paths. It is not committed.

## Key files

| File | Holds |
| --- | --- |
| `gizlet.toml` | The Store listing and the packages the release ships. |
| `src/main.rs` | The entry point, the main loop and the capture mode. |
| `src/app.rs` | The state machine: which screen is showing and what the buttons do on it. |
| `src/screens.rs` | Every screen and the battle HUD, laid out from the window's size. |
| `src/game.rs` | The battle rules. It only emits events; it draws nothing. |
| `src/levels.rs` | The 33 campaign stages, the rift rooms and the endless waves. |
| `src/data.rs` | Guns, modules, fighters, upgrades and talents. |
| `src/save.rs` | The save file. |
| `src/input.rs` | The controls, read through `gizlet-device-input`. |
| `src/audio.rs` | The synthesized sound effects and the four music tracks. |
| `src/art.rs` | The procedural art: fighters, enemies, bosses, bullets, panels. |
| `src/gfx.rs` | Drawing primitives, the layout and the text atlases. |
| `src/fx.rs` | Particles, floating numbers, screen shake and flashes. |
| `src/text.rs` | Every string, in Chinese and English. |
| `src/rng.rs` | The seeded random numbers, so a stage is the same on every run. |
| `src/store.rs` | The Store's icon, cover and pattern tile, drawn by the same renderer. |
| `store/` | The listing's art and the English and Chinese about pages. |
| `scripts/` | `dev.sh`, `package.sh`, `pack.py`, `capture.sh`, `store-art.sh`, `zig-cc`. |

## Screens

The layout reads the window's size every frame: the logical height is always
480 and the width follows the window, so a 640×480 handheld, a 1024×768 one
and any desktop window all see the same game. The battle fills the whole
screen, with compact icon clusters in the top corners. Checked at 1280×960,
1024×768 and 640×480.

## License

© 2026 圆教授 · 代码采用 MIT 许可，欢迎社区自由游玩与贡献。

MIT, see [LICENSE](LICENSE). Third-party assets and copied code are recorded
in [ASSETS.md](ASSETS.md).
