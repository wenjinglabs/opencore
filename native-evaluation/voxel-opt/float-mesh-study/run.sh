#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
: "${BASELINE_WORLD:?path to immutable 0.11 world.rs}"
: "${OUT:?output directory outside source}"
RUSTC="${RUSTC:-rustc}"
CPU="${CPU:-0}"
mkdir -p "$OUT"; OUT="$(realpath "$OUT")"
echo '5e5e9e3f9bc85cfd4fffa81fd7ebfcc79952ee575b520354c9f96d2a1ac264af  '"$BASELINE_WORLD" | sha256sum -c
# include! needs outer/plain docs. This changes comments only.
sed 's@^//!@//@' "$BASELINE_WORLD" > "$OUT/world-baseline.rs"
export FLOAT_MESH_WORLD_SOURCE="$OUT/world-baseline.rs"
"$RUSTC" --edition=2021 -O -C codegen-units=1 -Awarnings "$HERE/probe.rs" -o "$OUT/probe"
taskset -c "$CPU" "$OUT/probe" > "$OUT/candidate.csv"
"$RUSTC" --edition=2021 -O -C codegen-units=1 -Awarnings "$HERE/production_probe.rs" -o "$OUT/production"
taskset -c "$CPU" "$OUT/production" > "$OUT/production.csv"
"$RUSTC" --edition=2021 -O -Awarnings "$HERE/egl_probe.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$OUT/egl-probe"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 MESA_SHADER_CACHE_DISABLE=true "$OUT/egl-probe"
"$RUSTC" --edition=2021 -O -Awarnings --target aarch64-linux-android --crate-type lib --emit=obj "$HERE/../native/world.rs" -o "$OUT/world-arm64.o"
if [[ "${RUN_EGL_TIMING:-0}" == 1 ]]; then
    # Same actual renderer source, only the Vertex module import differs.
    sed -e 's@^//!@//@' -e 's@use crate::world::Vertex;@use crate::old::Vertex;@' \
        "$HERE/../native/render.rs" > "$OUT/render-old.rs"
    export FLOAT_MESH_RENDER_SOURCE="$OUT/render-old.rs"
    "$RUSTC" --edition=2021 -O -Awarnings -Ccodegen-units=1 "$HERE/egl_perf.rs" \
        -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$OUT/egl-perf"
    EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 MESA_SHADER_CACHE_DISABLE=true LP_NUM_THREADS=1 \
        taskset -c "$CPU" "$OUT/egl-perf" > "$OUT/egl-perf.csv"
fi
