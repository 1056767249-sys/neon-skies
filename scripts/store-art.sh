#!/usr/bin/env bash
# Renders the Store listing's art with the game's own renderer: the icon,
# the 16:9 cover, the seamless pattern tile, and six 1024x768 screenshots.
#
#   scripts/store-art.sh
#
# Writes store/icon.png, store/cover.png, store/pattern.png and
# store/screenshots/*.png, the paths gizlet.toml names.

set -euo pipefail
cd "$(dirname "$0")/.."

if [ -f scripts/local-env.sh ]; then
  # shellcheck disable=SC1091
  . scripts/local-env.sh
fi

bin="target/release/neon-skies"
[ -x "$bin" ] || bin="target/debug/neon-skies"
if [ ! -x "$bin" ]; then
  echo "build the game first: scripts/dev.sh build" >&2
  exit 1
fi

mkdir -p store/screenshots

render() {
  local scene="$1" out="$2" size="$3" lang="${4:-en}"
  NEON_SKIES_CAPTURE="$out" \
  NEON_SKIES_SCENE="$scene" \
  NEON_SKIES_LANG="$lang" \
  NEON_SKIES_WINDOW="$size" \
    "$bin"
  echo "wrote $out"
}

# The Store rounds the icon and clips it into the label window, so it is a
# full-bleed square; 1024 leaves room for every card size.
render icon store/icon.png 1024x1024
render cover store/cover.png 1920x1080
render pattern store/pattern.png 512x512

# 4:3 captures, the shape the Store asks for. English, since the listing's
# default page is English.
render title store/screenshots/01-title.png 1024x768
render combat store/screenshots/02-combat.png 1024x768
render boss store/screenshots/03-boss.png 1024x768
render hangar store/screenshots/04-hangar.png 1024x768
render upgrade store/screenshots/05-upgrade.png 1024x768
render rift store/screenshots/06-rift.png 1024x768
