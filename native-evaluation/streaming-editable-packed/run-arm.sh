#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; : "${RUSTC:?verified rustc}" "${NDK_LLVM:?verified NDK llvm}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
python3 "$here/generate.py"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-name packed_edit_probe --crate-type staticlib "$here/arm.rs" -o "$out/libprobe.a"
printf '{ global: opencore_editable_packed_compile_probe; local: *; };\n' >"$out/export.map"
"$NDK_LLVM/aarch64-linux-android29-clang" -shared -Wl,-u,opencore_editable_packed_compile_probe -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384 "-Wl,--version-script=$out/export.map" "$out/libprobe.a" -lEGL -lGLESv3 -llog -ldl -lm -o "$out/libpackededitprobe.so"
"$NDK_LLVM/llvm-strip" --strip-unneeded "$out/libpackededitprobe.so"
"$NDK_LLVM/llvm-readelf" -h -l -d --dyn-syms "$out/libpackededitprobe.so"
stat -c 'stripped bytes=%s' "$out/libpackededitprobe.so"
