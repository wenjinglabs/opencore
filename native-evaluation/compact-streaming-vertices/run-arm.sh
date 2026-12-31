#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}" "${NDK_LLVM:?verified NDK llvm bin path}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Awarnings --target aarch64-linux-android --crate-type staticlib "$here/arm.rs" -o "$out/libstream.a"
printf "{ global: opencore_compact_streaming_compile_probe; local: *; };\n" >"$out/probe.map"
"$NDK_LLVM/aarch64-linux-android29-clang" -shared -Wl,-u,opencore_compact_streaming_compile_probe -Wl,--no-undefined,-z,max-page-size=16384 -Wl,--version-script="$out/probe.map" "$out/libstream.a" -lGLESv3 -lEGL -ldl -llog -lm -o "$out/libstream.so"
"$NDK_LLVM/llvm-readelf" -h -l "$out/libstream.so"
"$NDK_LLVM/llvm-readelf" -Ws "$out/libstream.so" | grep -E 'opencore_compact_streaming_compile_probe|glDrawArrays|glUniform3fv|glVertexAttribIPointer|glUniform3f|glBufferData|eglGetCurrentContext'
