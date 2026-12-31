#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; : "${RUSTC:?verified rustc}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
python3 "$here/generate.py"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --test "$here/verify.rs" -o "$out/tests"
"$out/tests" --test-threads=1
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg synthetic_receipts -Clink-arg=-l:libEGL.so.1 -Clink-arg=-l:libGLESv2.so.2 "$here/egl.rs" -o "$out/egl"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/egl"
