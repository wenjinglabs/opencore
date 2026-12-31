#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?Rust 1.97 official compiler path}"
out="${1:-$(mktemp -d)}"; mkdir -p "$out"; out="$(realpath "$out")"
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind --crate-name typed_core_safe --crate-type rlib "$here/../voxel-opt/native/typed_core_safe.rs" -o "$out/libtyped_core_safe.rlib"
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Awarnings --extern "typed_core_safe=$out/libtyped_core_safe.rlib" -L "dependency=$out" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 "$here/probe.rs" -o "$out/preview_probe"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/preview_probe"
