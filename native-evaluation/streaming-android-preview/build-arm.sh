#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}" "${NDK_LLVM:?verified NDK llvm directory}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-type staticlib "$here/native/lib.rs" -o "$out/libstream.a"
"$NDK_LLVM/aarch64-linux-android29-clang" -std=c11 -O2 -fPIC -shared -Wl,--no-undefined,-z,max-page-size=16384 -Wl,--exclude-libs,ALL "$here/native/jni.c" "$out/libstream.a" -lEGL -lGLESv3 -ldl -llog -lm -o "$out/libstreamingpreview.so"
"$NDK_LLVM/llvm-strip" --strip-unneeded "$out/libstreamingpreview.so"
"$NDK_LLVM/llvm-readelf" -h -l -d --dyn-syms "$out/libstreamingpreview.so"
stat -c 'stripped bytes=%s' "$out/libstreamingpreview.so"
