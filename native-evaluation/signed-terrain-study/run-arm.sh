#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${RUSTC:?verified Rust compiler}" "${NDK_LLVM:?verified NDK llvm path}"
if [[ $# != 1 ]]; then echo 'usage: run-arm.sh OUTDIR' >&2; exit 2; fi
mkdir "$1";out="$(realpath "$1")"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Awarnings --target aarch64-linux-android --crate-type staticlib arm.rs -o "$out/libterrain.a"
printf "{ global: opencore_original_terrain_compile_probe; local: *; };\n" > "$out/probe.map"
"$NDK_LLVM/aarch64-linux-android29-clang" -shared -Wl,-u,opencore_original_terrain_compile_probe -Wl,--no-undefined,-z,max-page-size=16384 -Wl,--version-script="$out/probe.map" "$out/libterrain.a" -ldl -llog -lm -o "$out/libterrain.so"
"$NDK_LLVM/llvm-readelf" -h -l "$out/libterrain.so"
"$NDK_LLVM/llvm-readelf" -Ws "$out/libterrain.so" | grep opencore_original_terrain_compile_probe
sha256sum "$out/libterrain.so"
