#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified rustc}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
python3 "$here/generate.py"
flags=(--edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1)
"$RUSTC" "${flags[@]}" "$here/verify.rs" -o "$out/verify"
"$RUSTC" "${flags[@]}" "$here/bench.rs" -o "$out/bench"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
"$out/verify" >"$out/verify.csv" 2>"$out/verify.txt"
# Actual two independently pinned host affinities, sequentially; callers
# can choose allowed cores via env. Not physical ARM/mobile timing.
taskset -c "${AFFINITY_A:-2,3}" "$out/bench" "${PAIRS:-8}" >"$out/hostA.csv" 2>"$out/hostA.txt"
taskset -c "${AFFINITY_B:-5,6}" "$out/bench" "${PAIRS:-8}" >"$out/hostB.csv" 2>"$out/hostB.txt"
cat "$out/verify.txt" "$out/hostA.txt" "$out/hostB.txt"
