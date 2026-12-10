# Third-party assets

Neon Skies draws all of its art and synthesizes all of its sound at runtime,
so the only third-party file it ships is one font.

| Asset | Used for | Source | License |
| --- | --- | --- | --- |
| `assets/fonts/SourceHanSansCN-Bold-subset.otf` | Chinese and Latin text when the device has no `GizletSans-Bold.ttf` | Source Han Sans CN Bold, subset to GB2312 and Latin with `pyftsubset` | SIL Open Font License 1.1, see `assets/fonts/OFL.txt` |
| `scripts/zig-cc` | The C compiler and linker for the `aarch64-unknown-linux-gnu` package | Copied from [gizlet/overeaten](https://github.com/gizlet/overeaten) at `603e0e8ce458f6ea0c94e88cf462a44e881e647b` | MIT, Copyright (c) 2026 gizlet |

## The Store listing art

`store/icon.png`, `store/cover.png`, `store/pattern.png` and the six
screenshots are not drawn in an image editor: they are rendered at the exact
size by the game's own renderer, from `src/store.rs` (icon, cover, pattern)
and the screens in `src/screens.rs` (screenshots), through
`scripts/store-art.sh`. There is no third-party art in the listing.

## Code dependencies

| Crate | License |
| --- | --- |
| `raylib-sys` 6.0 | Zlib |
| `gizlet-device-input` v1.2.0 | MIT |
| `libc` | MIT OR Apache-2.0 |

raylib itself is built from source by `raylib-sys` on desktop targets and
linked from Gizlet runtime 1 on Gizlet OS.
