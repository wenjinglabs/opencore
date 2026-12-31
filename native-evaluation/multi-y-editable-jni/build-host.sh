#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified rustc}" "${JAVAC:?verified javac}" "${JNI_INCLUDE:?verified host JNI header}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
tmp="$(mktemp -d "$out/source.XXXXXXXX")";g="$tmp/generated";python3 "$h/prepare.py" "$g"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg scene_edit_jni_test --cfg service_fault --crate-type staticlib --crate-name editable_scene3d "$g/lib.rs" -o "$out/libeditable_scene3d.a"
cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -DEDIT3_HOST_TEST -I"$JNI_INCLUDE" -I"$JNI_INCLUDE/linux" "$h/native/jni.c" "$h/tests/egl.c" "$out/libeditable_scene3d.a" -Wl,--no-undefined,--exclude-libs,ALL -l:libEGL.so.1 -l:libGLESv2.so.2 -ldl -lpthread -lm -o "$out/libeditable3d.so"
mkdir -p "$out/classes"
"$JAVAC" -d "$out/classes" "$h/tests/android/content/Context.java" "$h/tests/io/opencore/voxelpreview/"*.java
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.Editable3DHostTest "$(mktemp -d "$out/fixtures.XXXXXXXX")"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.IndependentProfiles "$(mktemp -d "$out/profiles.XXXXXXXX")"
