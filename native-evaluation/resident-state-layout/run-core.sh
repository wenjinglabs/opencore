#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")" && pwd)";: "${RUSTC:?verified Rust 1.97}"
out="$(realpath -m "${1:?new scratch output}")";mkdir -p "$out"
flags=(--edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings)
for arm in A B;do
 g="$out/$arm";python3 "$h/prepare.py" "$g" core "$arm"
 if [[ "$arm" = A ]]; then
  cp "$h/emit-builtins.rs" "$g/emit-builtins.rs"
  "$RUSTC" "${flags[@]}" "$g/emit-builtins.rs" -o "$out/emit-builtins"
  "$out/emit-builtins" >"$out/rebuilt-table.rs";cmp "$out/rebuilt-table.rs" "$h/builtin-table.rs"
  rm "$g/emit-builtins.rs"
 fi
 "$RUSTC" "${flags[@]}" "$g/profile_main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/profile-$arm"
 "$out/profile-$arm" >"$out/profile-$arm.csv"
 "$RUSTC" "${flags[@]}" --cfg resident_plain "$g/profile_main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/plain-$arm"
 "$RUSTC" "${flags[@]}" --cfg service_fault --test "$g/profile_main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/tests-$arm"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/tests-$arm" --test-threads=1 --nocapture >"$out/core-$arm.txt" 2>&1
done
python3 "$h/validate-profile.py" "$out/profile-A.csv" "$out/profile-B.csv"
