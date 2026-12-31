#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust 1.97.0}"
: "${NDK:?verified NDK r27c}"
out="${1:-$root/build}"; mkdir -p "$out"; out="$(realpath "$out")"
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 --target aarch64-linux-android --crate-name voxelpreview --crate-type staticlib "$root/lib.rs" -o "$out/libvoxelpreview.a"
llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
"$llvm/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fPIC -O2 -shared "$root/jni.c" "$out/libvoxelpreview.a" -lGLESv3 -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$root/exports.map" -o "$out/libvoxelpreview.so"
"$llvm/llvm-strip" --strip-unneeded "$out/libvoxelpreview.so"
"$llvm/llvm-readelf" -h -l -d --dyn-syms "$out/libvoxelpreview.so" > "$out/elf.txt"
sha256sum "$out/libvoxelpreview.so"
