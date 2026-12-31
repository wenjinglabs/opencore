#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified rustc}" "${JNI_INCLUDE:?host JNI headers}" "${JAVAC:?verified javac}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
old="$here/../voxel-opt/native";ro="$here/../streaming-android-preview/native";edit="$here/native"
python3 "$edit/generate.py";python3 "$here/combined-exports.py" "$out/exports.map"
base=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0)
"$RUSTC" "${base[@]}" --crate-name typed_core_safe --crate-type rlib "$old/typed_core_safe.rs" -o "$out/libtyped_core_safe.rlib"
"$RUSTC" "${base[@]}" --extern "typed_core_safe=$out/libtyped_core_safe.rlib" -L "dependency=$out" --crate-name voxelpreview --crate-type staticlib "$old/lib.rs" -o "$out/libvoxelpreview.a"
"$RUSTC" "${base[@]}" -Coverflow-checks=yes -Awarnings --crate-name streaming_preview --crate-type staticlib "$ro/lib.rs" -o "$out/libstreaming_preview.a"
"$RUSTC" "${base[@]}" -Coverflow-checks=yes -Awarnings --crate-name editable_streaming --crate-type staticlib "$edit/lib.rs" -o "$out/libeditable_streaming.a"
cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -I"$JNI_INCLUDE" -I"$JNI_INCLUDE/linux" "$old/jni.c" "$ro/jni.c" "$edit/jni.c" "$out/libvoxelpreview.a" "$out/libstreaming_preview.a" "$out/libeditable_streaming.a" -Wl,--no-undefined,--gc-sections,"--version-script=$out/exports.map" -l:libGLESv2.so.2 -l:libEGL.so.1 -ldl -lpthread -lm -o "$out/libvoxelpreview.so"
cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -I"$JNI_INCLUDE" -I"$JNI_INCLUDE/linux" "$here/tests/host-egl.c" -Wl,--no-undefined -l:libEGL.so.1 -l:libGLESv2.so.2 -o "$out/libeditableegl.so"
mkdir -p "$out/classes"
"$JAVAC" -d "$out/classes" "$here/tests/android/content/Context.java" "$here/tests/io/opencore/voxelpreview/"*.java
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.EditableHostTest phase1 "$(mktemp -d "$out/private-fixture.XXXXXXXX")" 0
