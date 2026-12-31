#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
host=${HOST_JNI_DIR:?actual combined scene 22 host output with classes and one DSO}
test -d "$host/classes"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
mkdir "$out/source" "$out/classes"
python3 "$here/prepare.py" "$out/source"
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
if [ "${FULL:-0}" = 1 ]; then python3 "$here/extend-regressions.py" "$out/source"; fi
$compiler -encoding UTF-8 -cp "$host/classes" -d "$out/classes" "$out/source/"*.java
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
java -Xcheck:jni -Djava.library.path="$host" -cp "$out/classes:$host/classes" io.opencore.voxelpreview.Scene3DPresentRouteHostTest
if [ "${FULL:-0}" = 1 ]; then
  java -Xcheck:jni -Djava.library.path="$host" -cp "$out/classes:$host/classes" io.opencore.voxelpreview.Scene3DRouteHostTest
  java -Xcheck:jni -Djava.library.path="$host" -cp "$out/classes:$host/classes" io.opencore.voxelpreview.Scene3DPresentHostTest
fi
