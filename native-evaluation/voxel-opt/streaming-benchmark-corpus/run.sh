#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
src="$here/../android/src/io/opencore/voxelpreview"
host="${HOST_JNI_DIR:?actual canonical host JNI build}"
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT
if command -v javac >/dev/null; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -cp "$host/classes" -d "$out" "$src/BenchmarkPlan.java" "$src/BenchmarkRunner.java" "$src/BenchmarkReport.java" "$src/BenchmarkSession.java" "$src/StreamingNativeContract.java" "$here/CorpusTest.java"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$host" -cp "$out:$host/classes" io.opencore.voxelpreview.CorpusTest "$here"/plans/*.json
