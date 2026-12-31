#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ $# != 3 ]]; then echo "usage: run.sh /path/to/javac /path/to/android.jar /path/to/combined-host-out" >&2; exit 2; fi
J=$(realpath "$1"); SDK=$(realpath "$2"); HOST=$(realpath "$3")
D=$(mktemp -d); trap 'rm -rf "$D"' EXIT; mkdir "$D/src" "$D/classes"
python3 prepare.py "$D/src";S="$D/src"
"$J" -encoding UTF-8 -source 8 -target 8 -cp "$SDK:$HOST/classes" -d "$D/classes" "$S"/{Scene3DInfo,Scene3DPresentInfo,Scene3DRoute,Scene3DPresentJniAdapter,EglOwnerLoop,AndroidEgl14Backend,AndroidDisplayRef,SurfaceHolderEglBridge,Scene3DOwnerRoutePort,StreamingEntryGate,StreamingPreviewLaunch,Scene3DEntryHandoff,Scene3DManualSession,OriginalScene3DManualActivity,Scene3DInteractive,Scene3DInteractiveTicker,Scene3DTouchInput}.java
printf 'PASS SDK compile %s classes\n' "$(find "$D/classes" -name '*.class' | wc -l)"
"$J" -encoding UTF-8 -source 8 -target 8 -cp "$HOST/classes:$D/classes" -d "$D/classes" "$S"/{Scene3DManualSessionTest,Scene3DOwnerRouteHostTest,Scene3DInteractiveTest,Scene3DInteractiveHostTest,Scene3DInteractiveTickerTest,Scene3DInteractiveTickerHostTest}.java
java -cp "$D/classes:$HOST/classes" io.opencore.voxelpreview.Scene3DInteractiveTickerTest
python3 verify_wiring.py "$S"
sha256sum "$HOST/libvoxelpreview.so"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$HOST" -cp "$D/classes:$HOST/classes" io.opencore.voxelpreview.Scene3DInteractiveTickerHostTest
