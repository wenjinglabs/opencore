#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?official verified Rust 1.97}"
out="$(realpath -m "${1:?new scratch output}")";mkdir -p "$out"
for a in A B; do
 d="$out/$a";python3 "$h/prepare.py" "$d" core "$a"
 for mode in counted plain; do
  flags=();[[ "$mode" == plain ]]&&flags+=(--cfg wire_plain)
  "$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings "${flags[@]}" "$d/bench_main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/$mode-$a"
 done
 flags=();[[ "$a" == B ]]&&flags+=(--cfg wire_validation_candidate)
 "$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg service_fault "${flags[@]}" --test "$d/bench_main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/tests-$a"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/tests-$a" --test-threads=1 --nocapture >"$out/tests-$a.txt" 2>&1
done
