#!/usr/bin/env bash
# Rebuild all A/B/C fresh in a new scratch tree. The retained initial study
# reused exact hashed A/B binaries from the approved previous study.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";: "${RUSTC:?verified Rust 1.97}"
out="$(realpath -m "${1:?new scratch output}")";mkdir -p "$out"
flags=(--edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings)
python3 "$h/generate-packed.py" "$out/rebuilt";cmp "$h/packed-text.txt" "$out/rebuilt/packed-text.txt";cmp "$h/packed-offsets.rs" "$out/rebuilt/packed-offsets.rs"
for arm in A B C;do
 g="$out/$arm";python3 "$h/prepare.py" "$g" core "$arm"
 "$RUSTC" "${flags[@]}" "$g/profile_main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/profile-$arm"
 "$out/profile-$arm" >"$out/profile-$arm.csv"
 "$RUSTC" "${flags[@]}" --cfg resident_plain "$g/profile_main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/plain-$arm"
 "$RUSTC" "${flags[@]}" --cfg service_fault --test "$g/profile_main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/tests-$arm"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/tests-$arm" --test-threads=1 --nocapture >"$out/core-$arm.txt" 2>&1
done
cmp "$out/profile-B.csv" "$out/profile-C.csv"
python3 "$h/../resident-state-layout/validate-profile.py" "$out/profile-A.csv" "$out/profile-C.csv"
