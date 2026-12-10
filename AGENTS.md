# Neon Skies · 霓虹空战

A neon bullet-hell roguelite for Gizlet, in Rust and raylib. Setup, controls
and key files are in [README.md](README.md).

## Commands

Run these from the repository root. `./scripts/dev.sh test` must pass before
each commit. Also run `./scripts/dev.sh package` after changing the build,
packaging, assets or `gizlet.toml`.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Runs the desktop build with keyboard and controller input. |
| `./scripts/dev.sh build` | Builds the local executable from the committed lockfile. |
| `./scripts/dev.sh test` | Runs the unit tests; no display or handheld needed. |
| `./scripts/dev.sh package` | Writes the `.gzl` packages declared in `gizlet.toml` to `dist/` |
| `./scripts/dev.sh check` | Lints with clippy, warnings as errors. |
| `./scripts/dev.sh capture` | Renders one frame of each scene to `.capture/` for a visual check. |

## Gizlet rules

- `gizlet.toml` describes the app for the Store and devices, as the [format
  specification](https://github.com/gizlet/gizlet/blob/main/docs/gizlet-toml.md)
  defines. Keep `id`, the package targets and the save layout compatible with
  released versions.
- This is a hosted gizlet: it is published from this computer with
  `gizlet-publish.py`, and `gizlet.toml` carries the `hosted` key that
  `create` writes. Do not add `store-ci.yml` or `store-channels.yml`: a gizlet
  takes one route. GitHub Actions only builds packages here; it does not
  publish.
- Keep `version` plain, without a `-` or `+` suffix, and change it only
  through `gizlet-publish.py version`. gizlet.io keeps the version numbers.
- Design for the R36S's D-pad, A and B on every screen, with keyboard
  equivalents on desktop. Lay out from the screen's actual size, never a fixed
  resolution: the same package runs on the R36S (640×480), the R36MAX2
  (1024×768) and desktop windows of any size, so check at least 640×480,
  1024×768 and a resized desktop window. Confirm and back follow the
  Launcher's A/B setting in `GIZLET_SWAP_AB`.
- Read the keyboard and controllers through gizlet/device-input (gizlet/skill's
  `references/desktop-input.md`), which applies the player's mapping
  everywhere. Do not add a key table of the app's own, and do not read keys in
  the browser build.
- Keep saves and app state under `GIZLET_SAVE_DIR`. Choose localized text
  from `GIZLET_LANG`.
- Ship only code and assets the project may redistribute. Record each
  third-party asset in `ASSETS.md` and keep the license notices of copied code.
- Keep `README.md` and this file current when commands, controls, structure or
  rules change.

## Project rules

- The battle rules in `src/game.rs` only emit `Event`s. `src/app.rs` turns
  each event into particles, screen shake and a sound, and `src/screens.rs`
  draws. Keep it that way: rules are tested without a display.
- All art is drawn and all sound is synthesized at runtime. Do not add image
  or audio files; the only bundled asset is the fallback font.
- Every string lives in `src/text.rs` with both languages. A test fails when a
  string is missing one.
- Stages are built from a seed, so the same stage is the same on every run.
  Keep `src/rng.rs` deterministic.
- A change to anything visual needs a look at the result: run
  `./scripts/dev.sh capture` and read the PNGs in `.capture/`. The capture
  mode does not advance the game, so a posed battle stays as it was posed.

Started with [gizlet/skill](https://github.com/gizlet/skill) at
cc8d1f6ba316bc6563e582870f44966fee30549c. Use its migration guide to adopt
newer conventions.
