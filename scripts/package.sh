#!/usr/bin/env bash
# scripts/package.sh [TARGET...]
#
# Builds the named targets declared in gizlet.toml and writes their .gzl
# packages to dist/. With no target, builds the Gizlet OS package
# (aarch64-unknown-linux-gnu). Fails when this host cannot build a target.
#
# Needs Python 3.11 or newer; set PYTHON to choose the interpreter, since
# Windows runners provide `python` rather than `python3`.
#
#   aarch64-unknown-linux-gnu   zig, the Rust target, and GIZLET_RAYLIB_LIB
#                               pointing at Gizlet runtime 1's libraylib.so
#   x86_64-pc-windows-msvc      Visual Studio's C++ tools, CMake and LLVM
#   aarch64-apple-darwin        macOS with the Rust target added
#   x86_64-apple-darwin         macOS with the Rust target added
#   wasm32-unknown-emscripten   scripts/web.sh, which needs emscripten

set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

if [ -f scripts/local-env.sh ]; then
  # shellcheck disable=SC1091
  . scripts/local-env.sh
fi

fail() {
  echo "package.sh: $*" >&2
  exit 1
}

PYTHON=${PYTHON:-}
if [ -z "$PYTHON" ]; then
  for candidate in python3 python; do
    if command -v "$candidate" >/dev/null 2>&1 &&
      "$candidate" -c 'import sys; sys.exit(0 if sys.version_info >= (3, 11) else 1)' 2>/dev/null; then
      PYTHON=$candidate
      break
    fi
  done
fi
[ -n "$PYTHON" ] || fail "Python 3.11 or newer is needed; set PYTHON to its path"

field() { # field <key> [target]
  "$PYTHON" - "$1" "${2:-}" <<'PY'
import sys, tomllib
key, target = sys.argv[1], sys.argv[2]
spec = tomllib.load(open("gizlet.toml", "rb"))
if not target:
    print(spec[key])
else:
    for package in spec["packages"]:
        if package["target"] == target:
            print(package[key])
            break
    else:
        sys.exit(f"gizlet.toml declares no package for {target}")
PY
}

version=$(field version)
id=$(field id)
[ -f "$(field icon)" ] || fail "gizlet.toml names an icon that is not in the repository yet"

targets=("$@")
if [ ${#targets[@]} -eq 0 ]; then
  targets=(aarch64-unknown-linux-gnu)
fi

# Everything a package carries besides its entry: the project's own license
# and the font's.
licenses() { # licenses <package dir>
  mkdir -p "$1/licenses"
  cp LICENSE "$1/licenses/neon-skies-MIT.txt"
  cp assets/fonts/OFL.txt "$1/licenses/source-han-sans-OFL.txt"
}

for target in "${targets[@]}"; do
  tier=$(field tier "$target")
  entry=$(field entry "$target")

  if [ "$target" = wasm32-unknown-emscripten ]; then
    [ -f scripts/web.sh ] || fail "$target needs scripts/web.sh, which this repository does not have yet"
    bash scripts/web.sh
    # scripts/web.sh leaves the page and its files in dist/web.
    licenses dist/web
    "$PYTHON" scripts/pack.py dist/web "$target"
    continue
  fi

  out="dist/$id-$target-$tier"
  rm -rf "$out"
  mkdir -p "$out/$(dirname "$entry")"
  licenses "$out"

  case "$target" in
    aarch64-unknown-linux-gnu)
      [ -n "${GIZLET_RAYLIB_LIB:-}" ] || fail "$target needs GIZLET_RAYLIB_LIB, the folder holding runtime 1's libraylib.so"
      [ -f "$GIZLET_RAYLIB_LIB/libraylib.so" ] || fail "no libraylib.so in $GIZLET_RAYLIB_LIB"
      command -v zig >/dev/null 2>&1 || fail "$target needs zig on PATH"
      # bindgen reads raylib.h for the device: give it zig's glibc headers.
      zig_lib=$(zig env | sed -n -e 's/.*\.lib_dir = "\(.*\)".*/\1/p' -e 's/.*"lib_dir": *"\([^"]*\)".*/\1/p')
      inc=$zig_lib/libc/include
      [ -d "$inc/generic-glibc" ] || fail "zig's glibc headers are missing under $inc"
      export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$root/scripts/zig-cc"
      export CC_aarch64_unknown_linux_gnu="$root/scripts/zig-cc"
      export BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="-isystem $inc/aarch64-linux-gnu -isystem $inc/generic-glibc -isystem $inc/any-linux-any"
      GIZLET_APP_VERSION="$version" cargo build --release --locked --target "$target" --features gizlet-os
      cp "target/$target/release/neon-skies" "$out/$entry"
      ;;
    x86_64-pc-windows-msvc)
      GIZLET_APP_VERSION="$version" cargo build --release --locked --target "$target"
      cp "target/$target/release/neon-skies.exe" "$out/$entry"
      ;;
    aarch64-apple-darwin | x86_64-apple-darwin)
      GIZLET_APP_VERSION="$version" cargo build --release --locked --target "$target"
      cp "target/$target/release/neon-skies" "$out/$entry"
      ;;
    *)
      fail "this host cannot build $target, or it is not a target this script knows"
      ;;
  esac

  "$PYTHON" scripts/pack.py "$out" "$target"
done
