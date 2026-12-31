#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P);ne=$(cd "$here/../.." && pwd -P)
: "${TOOLS:?restored tools}" "${OUT:?explicit tested output}" "${FINITE_HOST:?selected host}" "${FINITE_HOST_HELPER:?host fixture root}"
export PATH="$TOOLS:$PATH"
out="$OUT";st="$out/version";a="$st/android";s="$a/src/io/opencore/voxelpreview"
[[ -d "$a" && ! -e "$out/tests" ]]
# Construct strictly scratch test tree and overlay exact generated candidate files.
mkdir -p "$out/tests/native-evaluation/voxel-opt"
e="$out/tests/native-evaluation";v="$e/voxel-opt"
for d in native-preview-feedback-client native-preview-telemetry native-preview-report-transport streaming-editable-android original-scene-owned-perf-report;do cp -a "$ne/$d" "$e/";done
for d in triage streaming-preview-android streaming-benchmark-android streaming-editable-ui-android sustained-feedback-prototype manual-feedback-android streaming-benchmark-plan streaming-benchmark-corpus;do cp -a "$ne/voxel-opt/$d" "$v/";done
cp -a "$a" "$v/android"
cp -a "$st/overlay/native-evaluation/." "$e/"
# Execute unchanged released-only transport policy and exact candidate client/UI ingress gates, no network.
bash "$e/native-preview-feedback-client/run.sh" candidate
bash "$v/manual-feedback-android/tests/run-stage-tests.sh" "$v/android" candidate
bash "$e/native-preview-report-transport/run.sh"
mkdir "$out/transport-027"
"$TOOLS/javac" -encoding UTF-8 -d "$out/transport-027" "$s/ManualFeedback.java" "$e/native-preview-report-transport/ManualReportTransport.java" "$here/Next027TransportTest.java"
java -cp "$out/transport-027" io.opencore.voxelpreview.Next027TransportTest
(cd "$v/triage" && env -u NATIVE_PREVIEW_SYNTHETIC_FIXTURES python3 -B -m unittest discover -p 'test_*.py')
# Same exact selected combined DSO and host-only fixture loaders.
(cd "$FINITE_HOST" && printf '%s  %s\n' eb8ec04253988a3bb0ca1e242363aa5b703cf7a6ba5995b8d72d2f5a501bd6dd libvoxelpreview.so | sha256sum -c -)
(cd "$FINITE_HOST_HELPER" && cat <<'PINS' |sha256sum -c -
74324b0c0f2c4dbea3b1b34bf0db40bd46ff123f00d416b946e4eeec81cca9da  classes/io/opencore/voxelpreview/FiniteScene3DHostEgl.class
8fe7c5ed5d7227744f83ad3c964d501fef2a3fdc3854df78145bd88ac747fdfd  classes/io/opencore/voxelpreview/StreamingHostEgl.class
a61323e37d4a171f4e85970931ab45b00671b4b7f970e63a3443b6f49cacfd10  classes/io/opencore/voxelpreview/StreamingPreviewActivity.class
5ae9ff5851711b5deb0b546001f8442101b9bc6cdd8adfd9a69ac13cb64c322c  classes/io/opencore/voxelpreview/EditableStreamingActivity.class
ac0a46f6a97e05c2ed8923721dc0f14a64fd0b3697d607686eedf754acbdddf0  classes/android/content/Context.class
ea9d32385b44e1ae338fd8bb242a945906e6dbb0bc1012be6b59c865d5192a0e  libhostegl.so
daa6f3e22cc138747df5f223591716819a3b3ddfe2f871457b710dd2c95079b5  libeditableegl.so
PINS
)
mkdir "$out/hostlink";h="$out/hostlink"
ln -s "$FINITE_HOST/libvoxelpreview.so" "$h/libvoxelpreview.so";ln -s "$FINITE_HOST_HELPER/classes" "$h/classes"
for f in libhostegl.so libeditableegl.so;do ln -s "$FINITE_HOST_HELPER/$f" "$h/$f";done
export HOST_JNI_DIR="$h"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
bash "$v/streaming-benchmark-android/tests/run-stage-tests.sh" "$v/android"
bash "$v/streaming-editable-ui-android/tests/run-stage-tests.sh" "$v/android"
# Real .24–.27 Java encoders using staged production pure source, not a version rewrite.
mkdir "$out/fixtures" "$out/pure";q="$out/fixtures";classes="$out/pure"
t="$v/triage"
"$TOOLS/javac" -encoding UTF-8 -d "$classes" "$s/ManualFeedback.java" "$s/FeedbackGate.java" "$s/ExitPolicy.java" "$e/native-preview-feedback-client/ManualFeedbackTest.java" "$v/manual-feedback-android/tests/FeedbackGateTest.java" \
 "$s/StreamingNativeContract.java" "$s/StreamingRoute.java" "$s/StreamingSnapshot.java" "$s/StreamingInput.java" "$s/StreamingEntryGate.java" "$v/streaming-preview-android/tests/StreamingRouteContractTest.java" "$t/Snapshot024LocalFixtures.java" "$t/Snapshot025LocalFixtures.java" "$t/Snapshot026LocalFixtures.java" "$t/Snapshot027LocalFixtures.java" \
 "$s/BenchmarkPlan.java" "$s/BenchmarkRunner.java" "$s/BenchmarkReport.java" "$s/BenchmarkSession.java" "$s/BenchmarkImportGate.java" "$s/BenchmarkPlanBytes.java" "$v/streaming-benchmark-android/tests/BenchmarkAndroidContractTest.java" "$t/Replay024LocalFixtures.java" "$t/Replay025LocalFixtures.java" "$t/Replay026LocalFixtures.java" "$t/Replay027LocalFixtures.java"
java -cp "$classes" io.opencore.voxelpreview.ManualFeedbackTest > "$q/coded.jsonl"
java -cp "$classes" io.opencore.voxelpreview.FeedbackGateTest json > "$q/ui.jsonl"
for k in 024 025 026 027;do
 java -cp "$classes" "io.opencore.voxelpreview.Snapshot${k}LocalFixtures" > "$q/snapshot$k.json"
 for m in valid max partial prescope-start_proof prescope-clock prescope-interrupted prescope-deadline prescope-native_status;do
  java -cp "$classes" "io.opencore.voxelpreview.Replay${k}LocalFixtures" "$m" > "$q/replay$k-$m.json"
 done
done
# Actual read-only native corpus evidence for .27 candidate only. New plan
# copies remain temporary; the prior .24 plan files and actual report bytes
# are immutable. Explicit host fixture .27 is the real plan target *before* execution.
mkdir "$q/corpus-reports" "$out/plans-027" "$out/corpus-class"
python3 - "$ne/voxel-opt/streaming-benchmark-corpus" "$out" <<'PY'
from pathlib import Path
import sys
c,o=map(Path,sys.argv[1:]);s=(c/"CorpusTest.java").read_text();a='||args[0].equals("0.24.0")))'
assert s.count(a)==1;s=s.replace(a,'||args[0].equals("0.24.0")||args[0].equals("0.25.0")||args[0].equals("0.26.0")||args[0].equals("0.27.0")))',1)
assert s.count('"0.24.0","0.25.0"})')==1;s=s.replace('"0.24.0","0.25.0"})','"0.24.0","0.25.0","0.26.0","0.27.0","0.28.0"})',1)
(o/"CorpusTest.java").write_text(s)
for f in sorted((c/"plans-024").glob("*.json")):
 b=f.read_bytes();assert b.count(b'"app_version": "0.24.0"')==1
 (o/"plans-027"/f.name).write_bytes(b.replace(b'"app_version": "0.24.0"',b'"app_version": "0.27.0"',1))
PY
"$TOOLS/javac" -encoding UTF-8 -cp "$classes:$h/classes" -d "$out/corpus-class" "$out/CorpusTest.java"
java -Xcheck:jni -Djava.library.path="$h" -cp "$out/corpus-class:$classes:$h/classes" io.opencore.voxelpreview.CorpusTest 0.27.0 "$q/corpus-reports" "$out/plans-027/"*.json
python3 - "$t" "$q" "$out/plans-027" <<'PY'
import json,hashlib,sys
from pathlib import Path
sys.path.insert(0,sys.argv[1]);from streaming_snapshot import parse as snap;from streaming_plan_replay import parse as replay,Invalid
q,p=map(Path,sys.argv[2:]);n=0
for f in q.glob("snapshot*.json"):
 r=json.loads(f.read_text());assert snap(r)[0][0]==r["app_version"];n+=1
for f in q.glob("replay*.json"):
 r=json.loads(f.read_text());assert replay(r).key[0]==r["app_version"];n+=1
assert n==36
for f in sorted((q/"corpus-reports").glob("*.json")):
 r=json.loads(f.read_text());a=replay(r);doc=(p/f.name[2:]).read_bytes();plan=json.loads(doc)
 assert a.key[0]=="0.27.0" and a.valid and r["plan_sha256"]==hashlib.sha256(doc).hexdigest() and r["observed_ok_frame_calls"]==sum(x["ticks"] for x in plan["steps"]);n+=1
 for mut in [dict(r,app_version="0.28.0"),dict(r,kind="owned_egl_operation_window")]:
  try:replay(mut)
  except Invalid:pass
  else:raise AssertionError("unknown shape accepted")
assert n==42
print("PASS 36 genuine Java legacy snapshot/replay local fixtures +6 actual .27 host reports; strict candidate parse, .28/other scope refused")
PY
node "$here/test-ingress.mjs" "$e/native-preview-telemetry" "$q"
# Full unchanged released Worker regression plus exact new candidate rejection test.
bash "$e/native-preview-telemetry/test/run-local.sh"
# Existing finite continuous + manual host regression against EXACT final versioned Java.
mkdir "$out/finite-classes" "$out/finite-player" "$out/finite-session"
F="$ne/multi-y-finite-ui";B="$ne/multi-y-finite-android/tests"
find "$s" -maxdepth 1 \( -name 'FiniteScene3D*.java' -o -name 'FiniteContinuousMetrics.java' \) ! -name '*ManualActivity.java' | LC_ALL=C sort > "$out/finite-sources"
printf '%s\n' "$s/EglOwnerLoop.java" "$s/StreamingEntryGate.java" "$s/EditableScene3DInfo.java" "$s/Scene3DTouchInput.java" "$ne/multi-y-editable-ui-3d/EditableScene3DInfoTest.java" "$F/FiniteScene3DInfoTest.java" "$F/FiniteScene3DManualSessionTest.java" "$F/FiniteScene3DManualSessionHostTest.java" "$B/FiniteScene3DManualFormIntentTest.java" "$B/FiniteScene3DManualActivityFlowHostTest.java" "$ne/multi-y-finite-interactive-android/tests/FiniteScene3DInteractiveTickerTest.java" "$ne/multi-y-finite-interactive-android/tests/FiniteScene3DInteractiveHostTest.java" "$st/metrics-tests/FiniteContinuousMetricsTest.java" "$st/metrics-tests/FiniteContinuousMetricsTickerTest.java" "$st/metrics-tests/FiniteContinuousMetricsHostTest.java" >> "$out/finite-sources"
"$TOOLS/javac" -encoding UTF-8 -cp "$h/classes" -d "$out/finite-classes" @"$out/finite-sources"
for c in FiniteScene3DManualFormIntentTest FiniteScene3DInfoTest FiniteScene3DManualSessionTest FiniteScene3DInteractiveTickerTest;do java -cp "$out/finite-classes:$h/classes" "io.opencore.voxelpreview.$c";done
mkdir "$out/metrics-reports"
java -cp "$out/finite-classes:$h/classes" io.opencore.voxelpreview.FiniteContinuousMetricsTest "$out/metrics-reports"
java -cp "$out/finite-classes:$h/classes" io.opencore.voxelpreview.FiniteContinuousMetricsTickerTest "$out/metrics-reports"
java -Xcheck:jni -Djava.library.path="$h" -cp "$out/finite-classes:$h/classes" io.opencore.voxelpreview.FiniteScene3DManualActivityFlowHostTest "$out/finite-player"
java -Xcheck:jni -Djava.library.path="$h" -cp "$out/finite-classes:$h/classes" io.opencore.voxelpreview.FiniteScene3DManualSessionHostTest "$out/finite-session"
for i in 1 2 3;do
 mkdir "$out/interactive-$i" "$out/metrics-host-$i" "$out/metrics-json-$i"
 java -Xcheck:jni -Djava.library.path="$h" -cp "$out/finite-classes:$h/classes" io.opencore.voxelpreview.FiniteScene3DInteractiveHostTest "$out/interactive-$i"
 java -Xcheck:jni -Djava.library.path="$h" -cp "$out/finite-classes:$h/classes" io.opencore.voxelpreview.FiniteContinuousMetricsHostTest "$out/metrics-host-$i" "$out/metrics-json-$i"
 cp "$out/metrics-json-$i/host-valid.json" "$out/metrics-reports/host-valid-$i.json"
 cp "$out/metrics-json-$i/host-held-invalid.json" "$out/metrics-reports/host-held-invalid-$i.json"
done
python3 -B "$st/metrics-tests/validate_reports.py" "$out/metrics-reports"
node "$st/metrics-tests/worker_denial.mjs" "$e/native-preview-telemetry" "$out/metrics-reports"
# Preserve exact .26 optional source-only actual host examples; no relabel.
mkdir "$out/prior-metrics"
python3 - "$ne/multi-y-finite-continuous-diagnostics-android" "$st/metrics-tests/validate_reports.py" "$out/prior-metrics" <<'PY'
from pathlib import Path
import importlib.util,sys
p,new,out=map(Path,sys.argv[1:])
def module(path,name):
 s=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(s);s.loader.exec_module(m);return m
old=module(p/"tests/validate_reports.py","old");candidate=module(new,"candidate")
lines=(p/"results/host-reports.jsonl").read_bytes().splitlines();assert len(lines)==6
for i,line in enumerate(lines):
 assert old.validate(line)["app_version"]=="0.26.0"
 try:candidate.validate(line)
 except candidate.Invalid:pass
 else:raise AssertionError("old optional metric version admitted")
 (out/f"prior-{i}.json").write_bytes(line)
print("PASS six exact prior optional .26 actual host examples retained old local validator; .27 validator refuses (no relabel)")
PY
node "$ne/multi-y-finite-continuous-diagnostics-android/tests/worker_denial.mjs" "$e/native-preview-telemetry" "$out/prior-metrics"
echo 'PASS final prospective exact source-only .27 version/local ingress/actual combined host gates (not Android runtime)'  
