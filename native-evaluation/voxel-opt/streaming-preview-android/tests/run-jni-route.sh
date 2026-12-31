#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
source="${SOURCE_DIR:-$here/../src/io/opencore/voxelpreview}"
native="${HOST_JNI_DIR:?set HOST_JNI_DIR to directory containing libstreamingpreview.so and classes}"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -cp "$native/classes" -d "$out" "$source/StreamingNativeContract.java" "$source/StreamingRoute.java" "$source/StreamingSnapshot.java" "$here/StreamingRouteJniTest.java"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$native" -cp "$out:$native/classes" io.opencore.voxelpreview.StreamingRouteJniTest
