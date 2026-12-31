#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified rustc}" "${JAVAC:?verified javac}" "${JNI_INCLUDE:?host JNI header}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
# Pinned original prepare scripts require fresh generated tree.
scratch="$(mktemp -d "$out/source.XXXXXXXX")";gen="$scratch/generated"
python3 "$here/prepare.py" "$gen"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg service_fault --crate-type staticlib --crate-name scene3_preview "$gen/lib.rs" -o "$out/libscene3.a"
cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -DSCENE_HOST_TEST -I"$JNI_INCLUDE" -I"$JNI_INCLUDE/linux" "$here/native/jni.c" "$here/tests/host-egl.c" "$out/libscene3.a" -Wl,--no-undefined,--exclude-libs,ALL -l:libEGL.so.1 -l:libGLESv2.so.2 -ldl -lpthread -lm -o "$out/libscene3preview.so"
mkdir -p "$out/classes"
"$JAVAC" -d "$out/classes" "$here/tests/io/opencore/voxelpreview/"*.java
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.Scene3DHostTest
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.Independent
