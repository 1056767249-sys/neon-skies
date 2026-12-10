#!/usr/bin/env bash
# The one entry point for building, testing, running and packaging the game.
#
#   scripts/dev.sh run                run the desktop build with keyboard and controller
#   scripts/dev.sh build              build the local executable
#   scripts/dev.sh test               run the automated tests
#   scripts/dev.sh package [TARGET..] write the .gzl packages to dist/
#   scripts/dev.sh release            build the optimized desktop executable
#   scripts/dev.sh check              lint with clippy, warnings as errors
#   scripts/dev.sh capture [ARGS]     render one frame of each scene to .capture/
#
# `scripts/local-env.sh`, when it exists, is sourced first: it is where a
# machine keeps its own toolchain paths and is not committed.

set -euo pipefail
cd "$(dirname "$0")/.."

if [ -f scripts/local-env.sh ]; then
  # shellcheck disable=SC1091
  . scripts/local-env.sh
fi

mode=${1:-build}
if [ $# -gt 0 ]; then
  shift
fi

case "$mode" in
  run) exec cargo run --locked -- "$@" ;;
  build) exec cargo build --locked "$@" ;;
  release) exec cargo build --locked --release "$@" ;;
  test) exec cargo test --locked "$@" ;;
  check) exec cargo clippy --locked --all-targets -- -D warnings ;;
  capture) exec bash scripts/capture.sh "$@" ;;
  package) exec bash scripts/package.sh "$@" ;;
  *)
    echo "usage: scripts/dev.sh [run|build|release|test|check|capture|package] [arguments]" >&2
    exit 2
    ;;
esac
