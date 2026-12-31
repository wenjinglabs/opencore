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
prod="$source/android/src/io/opencore/voxelpreview"
# Released 0.18/0.19/0.20 snapshot and native Info encoders must exactly match the
# independently reviewed 0.17 schema source, not a transformed JSON string.
cmp "$s/StreamingSnapshot.java" "$prod/StreamingSnapshot.java"
cmp "$s/StreamingNativeContract.java" "$prod/StreamingNativeContract.java"
$compiler -encoding UTF-8 -d "$out/snap" "$prod/StreamingNativeContract.java" "$s/StreamingRoute.java" "$prod/StreamingSnapshot.java" "$s/StreamingInput.java" "$s/StreamingEntryGate.java" "$snap/tests/StreamingRouteContractTest.java" "$here/Snapshot018Fixtures.java" "$here/Snapshot019Fixtures.java" "$here/Snapshot020Fixtures.java"
java -cp "$out/snap" io.opencore.voxelpreview.StreamingRouteContractTest snapshot > "$out/snapshot.json"
java -cp "$out/snap" io.opencore.voxelpreview.Snapshot018Fixtures > "$out/snapshot018.json"
java -cp "$out/snap" io.opencore.voxelpreview.Snapshot019Fixtures > "$out/snapshot019.json"
java -cp "$out/snap" io.opencore.voxelpreview.Snapshot020Fixtures > "$out/snapshot020.json"
$compiler -encoding UTF-8 -d "$out/plan" "$plan/"*.java "$source/android/src/io/opencore/voxelpreview/StreamingNativeContract.java" "$here/EncoderFixtures.java"
java -cp "$out/plan" io.opencore.voxelpreview.BenchmarkPlanTest valid > "$out/plan-valid.json"
java -cp "$out/plan" io.opencore.voxelpreview.BenchmarkPlanTest invalid > "$out/plan-invalid.json"
java -cp "$out/plan" io.opencore.voxelpreview.EncoderFixtures max > "$out/plan-max.json"
java -cp "$out/plan" io.opencore.voxelpreview.EncoderFixtures prescope > "$out/plan-prescope.json"
python3 -B "$here/snapshot_parity.py" "$out/snapshot.json" "$source/triage" > "$out/snapshot-cases.ndjson"
python3 -B "$here/snapshot_parity.py" "$out/snapshot018.json" "$source/triage" >> "$out/snapshot-cases.ndjson"
python3 -B "$here/snapshot_parity.py" "$out/snapshot019.json" "$source/triage" >> "$out/snapshot-cases.ndjson"
python3 -B "$here/snapshot_parity.py" "$out/snapshot020.json" "$source/triage" >> "$out/snapshot-cases.ndjson"
# Exact prospective staged Android 0.18 target, with existing synthetic
# native API stand-in; no version transformation in these fixtures.
stage="$source/streaming-benchmark-android"
ss="$stage/src/io/opencore/voxelpreview"
mkdir "$out/staged"
$compiler -encoding UTF-8 -d "$out/staged" "$ss/BenchmarkPlan.java" "$ss/BenchmarkRunner.java" "$ss/BenchmarkReport.java" "$ss/BenchmarkSession.java" "$ss/BenchmarkImportGate.java" "$ss/BenchmarkPlanBytes.java" "$ss/StreamingEntryGate.java" "$source/android/src/io/opencore/voxelpreview/StreamingNativeContract.java" "$stage/tests/BenchmarkAndroidContractTest.java" "$here/Replay018Fixtures.java" "$here/Replay019Fixtures.java" "$here/Replay020Fixtures.java"
for mode in valid partial max prescope-start_proof prescope-clock prescope-interrupted prescope-deadline prescope-native_status; do
  java -cp "$out/staged" io.opencore.voxelpreview.Replay018Fixtures "$mode" > "$out/replay018-$mode.json"
  java -cp "$out/staged" io.opencore.voxelpreview.Replay019Fixtures "$mode" > "$out/replay019-$mode.json"
  java -cp "$out/staged" io.opencore.voxelpreview.Replay020Fixtures "$mode" > "$out/replay020-$mode.json"
done
python3 -B "$here/replay_parity.py" "$out" "$source/triage" > "$out/replay-cases.ndjson"
NATIVE_PREVIEW_SYNTHETIC_FIXTURES="$out" python3 -B "$source/triage/test_streaming_plan_replay.py"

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
