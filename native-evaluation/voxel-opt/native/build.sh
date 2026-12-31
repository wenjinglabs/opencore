#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust 1.97.0}"
: "${NDK:?verified NDK r27c}"
out="${1:-$root/build}"; mkdir -p "$out"; out="$(realpath "$out")"
# Direct Rust safe-core link. Excludes standalone staged transfer FFI.
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 --target aarch64-linux-android --crate-name typed_core_safe --crate-type rlib "$root/typed_core_safe.rs" -o "$out/libtyped_core_safe.rlib"
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 --target aarch64-linux-android --extern "typed_core_safe=$out/libtyped_core_safe.rlib" -L "dependency=$out" --crate-name voxelpreview --crate-type staticlib "$root/lib.rs" -o "$out/libvoxelpreview.a"
llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
"$llvm/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fPIC -O2 -shared "$root/jni.c" "$out/libvoxelpreview.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$root/exports.map" -o "$out/libvoxelpreview.so"
"$llvm/llvm-strip" --strip-unneeded "$out/libvoxelpreview.so"
"$llvm/llvm-readelf" -h -l -d --dyn-syms "$out/libvoxelpreview.so" > "$out/elf.txt"
sha256sum "$out/libvoxelpreview.so"
