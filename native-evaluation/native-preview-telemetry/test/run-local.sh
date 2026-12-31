#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
source="$here/../../voxel-opt"
snap="$source/streaming-preview-android"
s="$snap/src/io/opencore/voxelpreview"
plan="$source/streaming-benchmark-plan"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
mkdir "$out/snap" "$out/plan"
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -d "$out/snap" "$s/StreamingNativeContract.java" "$s/StreamingRoute.java" "$s/StreamingSnapshot.java" "$s/StreamingInput.java" "$s/StreamingEntryGate.java" "$snap/tests/StreamingRouteContractTest.java"
java -cp "$out/snap" io.opencore.voxelpreview.StreamingRouteContractTest snapshot > "$out/snapshot.json"
$compiler -encoding UTF-8 -d "$out/plan" "$plan/"*.java "$source/android/src/io/opencore/voxelpreview/StreamingNativeContract.java" "$here/EncoderFixtures.java"
java -cp "$out/plan" io.opencore.voxelpreview.BenchmarkPlanTest valid > "$out/plan-valid.json"
java -cp "$out/plan" io.opencore.voxelpreview.BenchmarkPlanTest invalid > "$out/plan-invalid.json"
java -cp "$out/plan" io.opencore.voxelpreview.EncoderFixtures max > "$out/plan-max.json"
java -cp "$out/plan" io.opencore.voxelpreview.EncoderFixtures prescope > "$out/plan-prescope.json"
python3 -B "$here/snapshot_parity.py" "$out/snapshot.json" "$source/triage" > "$out/snapshot-cases.ndjson"
# Optional existing canonical actual host JNI/EGL test-only report capture.
# Isolated source copy only; original host harness not modified. No device.
if [ -n "${HOST_JNI_DIR:-}" ]; then
  mkdir "$out/actual"
  python3 - "$plan/host/BenchmarkActualHostTest.java" "$out/actual/BenchmarkActualHostTest.java" <<'PY'
from pathlib import Path
import sys
s=Path(sys.argv[1]).read_text()
needle='try(Fixture f=new Fixture(p)){a=f.finish();}'
assert s.count(needle)==1
s=s.replace(needle,'try(Fixture f=new Fixture(p)){a=f.finish();if(args.length==1&&args[0].equals("local-report")) {System.out.print(BenchmarkReport.json(f.runner.report()));return;}}')
Path(sys.argv[2]).write_text(s)
PY
  $compiler -encoding UTF-8 -cp "$HOST_JNI_DIR/classes" -d "$out/actual" "$plan/BenchmarkPlan.java" "$plan/BenchmarkRunner.java" "$plan/BenchmarkReport.java" "$source/android/src/io/opencore/voxelpreview/StreamingNativeContract.java" "$out/actual/BenchmarkActualHostTest.java"
  EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$HOST_JNI_DIR" -cp "$out/actual:$HOST_JNI_DIR/classes" io.opencore.voxelpreview.BenchmarkActualHostTest local-report > "$out/plan-host.json"
fi
NATIVE_PREVIEW_SYNTHETIC_FIXTURES="$out" node --test "$here/worker.test.mjs"
