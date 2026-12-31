#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
: "${OUT:?output directory outside repo}"
RUSTC="${RUSTC:-rustc}"
CPU="${CPU:-0}"
mkdir -p "$OUT"
"$RUSTC" --edition=2021 -O -Ccodegen-units=1 -Awarnings "$HERE/probe.rs" -o "$OUT/probe"
taskset -c "$CPU" "$OUT/probe" > "$OUT/host.csv"
for target in egl_probe egl_depth egl_perf; do
    "$RUSTC" --edition=2021 -O -Ccodegen-units=1 -Awarnings "$HERE/$target.rs" \
        -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$OUT/$target"
    EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 MESA_SHADER_CACHE_DISABLE=true LP_NUM_THREADS=1 \
        taskset -c "$CPU" "$OUT/$target" > "$OUT/$target.txt"
done
"$RUSTC" --edition=2021 -O -Awarnings --target aarch64-linux-android --crate-type lib --emit=obj "$HERE/arm.rs" -o "$OUT/ordered-arm64.o"
