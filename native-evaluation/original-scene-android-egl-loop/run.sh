#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ $# != 3 ]]; then echo "usage: run.sh /path/to/javac /path/to/android.jar /path/to/verified-combined-host-out" >&2; exit 2; fi
JAVAC=$(realpath "$1"); SDK=$(realpath "$2"); HOST=$(realpath "$3")
OUT=$(mktemp -d); trap 'rm -rf "$OUT"' EXIT
mkdir -p "$OUT/sdk" "$OUT/test"
"$JAVAC" -source 8 -target 8 -classpath "$SDK" -d "$OUT/sdk" EglOwnerLoop.java AndroidDisplayRef.java AndroidEgl14Backend.java SurfaceHolderEglBridge.java
printf 'PASS Android SDK compile classes=%s\n' "$(find "$OUT/sdk" -name '*.class' | wc -l)"
"$JAVAC" -source 8 -target 8 -classpath "$HOST/classes" -d "$OUT/test" EglOwnerLoop.java AndroidDisplayRef.java EglOwnerLoopTest.java EglOwnerHostTest.java
java -cp "$OUT/test" io.opencore.voxelpreview.EglOwnerLoopTest
sha256sum "$HOST/libvoxelpreview.so"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Djava.library.path="$HOST" -cp "$OUT/test:$HOST/classes" io.opencore.voxelpreview.EglOwnerHostTest
