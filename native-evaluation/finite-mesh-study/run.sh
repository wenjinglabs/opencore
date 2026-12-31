#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
RUSTC=${RUSTC:-rustc}
TMP=$(mktemp -d)
trap 'rm -f "$TMP/verify" "$TMP/bench" "$TMP/render" "$TMP/arm.o"; rmdir "$TMP"' EXIT
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 verify.rs -o "$TMP/verify"
"$TMP/verify"
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 bench.rs -o "$TMP/bench"
if [[ -n "${CPU:-}" ]]; then taskset -c "$CPU" "$TMP/bench" >"${OUT:-host-reproduced.csv}" 2>"${TABLE_OUT:-table-reproduced.txt}"
else "$TMP/bench" >"${OUT:-host-reproduced.csv}" 2>"${TABLE_OUT:-table-reproduced.txt}"; fi
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 render-probe.rs -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$TMP/render"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 MESA_SHADER_CACHE_DISABLE=true LP_NUM_THREADS=2 "$TMP/render"
if [[ "${ARM64:-0}" == 1 ]]; then
 "$RUSTC" --edition=2024 -Copt-level=3 --crate-type=lib --emit=obj --target=aarch64-linux-android arm.rs -o "$TMP/arm.o"
 file "$TMP/arm.o"
fi
