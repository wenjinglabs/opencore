#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")"&&pwd); N=$(dirname "$here")
[[ $# == 4 ]]||{ echo 'usage: run-host.sh ANDROID_JAR VERIFIED_HOST_OUT EXACT_DSO_SHA NEW_OUT' >&2;exit 2; }
sdk=$(realpath "$1");host=$(realpath "$2");out="$4";[[ ! -e "$out" && "$3" =~ ^[0-9a-f]{64}$ && "$(sha256sum "$host/libvoxelpreview.so"|cut -d' ' -f1)" == "$3" ]]||exit 2
mkdir -p "$out/classes";out=$(realpath "$out");g="$out/generated"
(cd "$N";sha256sum -c - <<'PINS'
d6955db325f9806f1578a3d86a91be3a85c87ad1d1677578a2ebc7da83fda7ab  original-scene-manual-activity-3d/Scene3DManualSessionTest.java
aa83feff71607bdc7cd1c4f6bf3d2af3634be85b18aaafdafcbdfc43efed163a  original-scene-owner-route-glue/Scene3DOwnerRouteHostTest.java
PINS
)
python3 -B "$here/prepare.py" "$g"
python3 -B "$here/verify_wiring.py" "$g" > "$out/wiring.txt"
java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -source 8 -target 8 -cp "$sdk:$host/classes" -d "$out/classes" "$g"/{Scene3DInfo,Scene3DPresentInfo,Scene3DRoute,Scene3DPresentJniAdapter,EglOwnerLoop,AndroidEgl14Backend,AndroidDisplayRef,SurfaceHolderEglBridge,Scene3DOwnerRoutePort,StreamingEntryGate,StreamingPreviewLaunch,Scene3DEntryHandoff,Scene3DManualSession,OriginalScene3DManualActivity,Scene3DInteractive,Scene3DInteractiveTicker,Scene3DTouchInput,OwnedEglPerfWindow,OwnedRouteDiagnostics}.java >"$out/sdk.log" 2>&1
printf 'PASS SDK Java8 compile: %s classes (no Android runtime)\n' "$(find "$out/classes" -name '*.class'|wc -l)" > "$out/sdk.txt"
java -m jdk.compiler/com.sun.tools.javac.Main -cp "$out/classes:$host/classes" -d "$out/classes" "$N/original-scene-manual-activity-3d/Scene3DManualSessionTest.java" "$N/original-scene-owner-route-glue/Scene3DOwnerRouteHostTest.java" "$here/InteractiveDiagnosticsHostTest.java"
sha256sum "$host/libvoxelpreview.so" "$g"/*.java "$here/InteractiveDiagnosticsHostTest.java" |awk '{n=$2;sub(/^.*\//,"",n);print $1,n}' >"$out/inputs.sha256"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
for case in InteractiveDiagnosticsHostTest Scene3DManualSessionTest;do
  if [[ "$case" == InteractiveDiagnosticsHostTest ]];then target=report.jsonl;else target=unarmed.txt;fi
  timeout 180 java -Xcheck:jni -Djava.library.path="$host" -cp "$out/classes:$host/classes" "io.opencore.voxelpreview.$case" >"$out/$target" 2>"$out/$case.log"
  test ! -s "$out/$case.log"
done
python3 -B "$here/analyze.py" "$out/report.jsonl" > "$out/summary.json"
cat "$out/sdk.txt" "$out/wiring.txt" "$out/unarmed.txt";tail -1 "$out/report.jsonl"
