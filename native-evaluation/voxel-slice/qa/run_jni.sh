#!/bin/bash
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
Q="$ROOT/voxel-slice/qa"
N="$ROOT/voxel-slice/native"
T="$ROOT/voxel-tools"
J="$T/sdk/ndk/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/include"
mkdir -p "$Q/host-jni"
cp "$J/jni.h" "$Q/host-jni/jni.h"
"$T/rust/bin/rustc" --edition=2024 -C opt-level=2 -C panic=unwind --crate-name voxelpreview --crate-type staticlib "$N/lib.rs" -o "$Q/host-jni/libvoxel.a"
cc -shared -fPIC -O2 -I"$Q/host-jni" "$N/jni.c" "$Q/host-jni/libvoxel.a" -Wl,--no-undefined -l:libGLESv2.so.2 -ldl -lm -pthread -o "$Q/host-jni/libvoxel.so"
"$T/javac" -d "$Q/host-jni" "$Q/MainActivity.java"
java -Xcheck:jni -cp "$Q/host-jni" io.opencore.voxelpreview.MainActivity "$Q/host-jni/libvoxel.so"
