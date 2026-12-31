#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";: "${RUSTC:?}"
stage="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
python3 "$h/prepare.py" "$stage" "$out/scene"
g="$out/scene/compact"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg service_fault --test "$g/main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/tests"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/tests" --test-threads=1 --nocapture
