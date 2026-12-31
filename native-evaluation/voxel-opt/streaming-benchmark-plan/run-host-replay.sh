#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
native="$here/../android/src/io/opencore/voxelpreview/StreamingNativeContract.java"
host="${HOST_JNI_DIR:?set HOST_JNI_DIR to canonical combined libvoxelpreview.so/libhostegl.so and exact stub classes}"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -cp "$host/classes" -d "$out" "$here/BenchmarkPlan.java" "$here/BenchmarkRunner.java" "$here/BenchmarkReport.java" "$native" "$here/host/BenchmarkActualHostTest.java"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$host" -cp "$out:$host/classes" io.opencore.voxelpreview.BenchmarkActualHostTest
