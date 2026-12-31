#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings "$here/verify.rs" -o "$out/verify"
"$out/verify"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 "$here/egl.rs" -o "$out/egl"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/egl"
