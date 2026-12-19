#!/usr/bin/env bash
# Renders one frame of each scene with the game's own renderer, so the art
# can be checked before it goes to the store.
#
#   scripts/capture.sh [outdir] [WxH] [lang]
#
# Defaults: .capture, 1280x960, zh. Set NEON_SKIES_SCENES to a shorter list
# to render only some scenes.

set -euo pipefail
cd "$(dirname "$0")/.."

if [ -f scripts/local-env.sh ]; then
  # shellcheck disable=SC1091
  . scripts/local-env.sh
fi

out="${1:-.capture}"
size="${2:-1280x960}"
lang="${3:-zh}"
mkdir -p "$out"

bin="target/release/neon-skies"
[ -x "$bin" ] || bin="target/debug/neon-skies"
if [ ! -x "$bin" ]; then
  echo "build the game first: scripts/dev.sh build" >&2
  exit 1
fi

scenes="${NEON_SKIES_SCENES:-cutscene title hangar map combat boss rift elite upgrade loot result settings challenge codex bossrush abyss ascension}"
for scene in $scenes; do
  NEON_SKIES_CAPTURE="$out/$scene.png" \
  NEON_SKIES_SCENE="$scene" \
  NEON_SKIES_LANG="$lang" \
  NEON_SKIES_WINDOW="$size" \
    "$bin"
  echo "wrote $out/$scene.png"
done
