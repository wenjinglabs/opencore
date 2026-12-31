#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified rustc}" "${JAVAC:?verified javac}" "${JNI_INCLUDE:?verified host header}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
tmp="$(mktemp -d "$out/source.XXXXXXXX")";g="$tmp/generated";python3 "$h/prepare.py" "$g"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg scene_edit_jni_test --cfg service_fault --crate-type staticlib --crate-name finite_scene3d "$g/lib.rs" -o "$out/libfinite_scene3d.a"
cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -DEDIT3_HOST_TEST -I"$JNI_INCLUDE" -I"$JNI_INCLUDE/linux" "$g/jni.c" "$g/tests/egl.c" "$out/libfinite_scene3d.a" -Wl,--no-undefined,--exclude-libs,ALL -l:libEGL.so.1 -l:libGLESv2.so.2 -ldl -lpthread -lm -o "$out/libfinite3d.so"
mkdir -p "$out/classes"
"$JAVAC" -d "$out/classes" "$g/tests/Context.java" "$g/tests/FiniteScene3DPreview.java" "$g/tests/FiniteScene3DHostEgl.java" "$h/tests/io/opencore/voxelpreview/Finite3DHostTest.java" "$h/tests/io/opencore/voxelpreview/ReviewerFiniteProfiles.java"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.Finite3DHostTest "$(mktemp -d "$out/fixtures.XXXXXXXX")"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.ReviewerFiniteProfiles "$(mktemp -d "$out/finite-profiles.XXXXXXXX")"
