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
# Released 0.18/0.19/0.20/0.21/0.22 snapshot and native Info encoders must exactly match the
# independently reviewed 0.17 schema source, not a transformed JSON string.
cmp "$s/StreamingSnapshot.java" "$prod/StreamingSnapshot.java"
cmp "$s/StreamingNativeContract.java" "$prod/StreamingNativeContract.java"
$compiler -encoding UTF-8 -d "$out/snap" "$prod/StreamingNativeContract.java" "$s/StreamingRoute.java" "$prod/StreamingSnapshot.java" "$s/StreamingInput.java" "$s/StreamingEntryGate.java" "$snap/tests/StreamingRouteContractTest.java" "$here/Snapshot018Fixtures.java" "$here/Snapshot019Fixtures.java" "$here/Snapshot020Fixtures.java" "$source/triage/Snapshot021LocalFixtures.java" "$source/triage/Snapshot022LocalFixtures.java" "$source/triage/Snapshot023LocalFixtures.java" "$source/triage/Snapshot024LocalFixtures.java"
java -cp "$out/snap" io.opencore.voxelpreview.StreamingRouteContractTest snapshot > "$out/snapshot.json"
java -cp "$out/snap" io.opencore.voxelpreview.Snapshot018Fixtures > "$out/snapshot018.json"
java -cp "$out/snap" io.opencore.voxelpreview.Snapshot019Fixtures > "$out/snapshot019.json"
java -cp "$out/snap" io.opencore.voxelpreview.Snapshot020Fixtures > "$out/snapshot020.json"
java -cp "$out/snap" io.opencore.voxelpreview.Snapshot021LocalFixtures > "$out/snapshot021.json"
java -cp "$out/snap" io.opencore.voxelpreview.Snapshot022LocalFixtures > "$out/snapshot022.json"
java -cp "$out/snap" io.opencore.voxelpreview.Snapshot023LocalFixtures > "$out/snapshot023.json"
java -cp "$out/snap" io.opencore.voxelpreview.Snapshot024LocalFixtures > "$out/snapshot024.json"
$compiler -encoding UTF-8 -d "$out/plan" "$plan/"*.java "$source/android/src/io/opencore/voxelpreview/StreamingNativeContract.java" "$here/EncoderFixtures.java"
java -cp "$out/plan" io.opencore.voxelpreview.BenchmarkPlanTest valid > "$out/plan-valid.json"
java -cp "$out/plan" io.opencore.voxelpreview.BenchmarkPlanTest invalid > "$out/plan-invalid.json"
java -cp "$out/plan" io.opencore.voxelpreview.EncoderFixtures max > "$out/plan-max.json"
java -cp "$out/plan" io.opencore.voxelpreview.EncoderFixtures prescope > "$out/plan-prescope.json"
python3 -B "$here/snapshot_parity.py" "$out/snapshot.json" "$source/triage" > "$out/snapshot-cases.ndjson"
python3 -B "$here/snapshot_parity.py" "$out/snapshot018.json" "$source/triage" >> "$out/snapshot-cases.ndjson"
python3 -B "$here/snapshot_parity.py" "$out/snapshot019.json" "$source/triage" >> "$out/snapshot-cases.ndjson"
python3 -B "$here/snapshot_parity.py" "$out/snapshot020.json" "$source/triage" >> "$out/snapshot-cases.ndjson"
python3 -B "$here/snapshot_parity.py" "$out/snapshot021.json" "$source/triage" >> "$out/snapshot-cases.ndjson"
python3 -B "$here/snapshot_parity.py" "$out/snapshot022.json" "$source/triage" >> "$out/snapshot-cases.ndjson"
python3 -B "$here/snapshot_parity.py" "$out/snapshot023.json" "$source/triage" >> "$out/snapshot-cases.ndjson"
python3 -B "$here/snapshot_parity.py" "$out/snapshot024.json" "$source/triage" >> "$out/snapshot-cases.ndjson"
# Exact prospective staged Android 0.18 target, with existing synthetic
# native API stand-in; no version transformation in these fixtures.
stage="$source/streaming-benchmark-android"
ss="$stage/src/io/opencore/voxelpreview"
mkdir "$out/staged"
for c in BenchmarkPlan BenchmarkRunner BenchmarkReport BenchmarkSession BenchmarkImportGate BenchmarkPlanBytes; do
  cmp "$ss/$c.java" "$prod/$c.java"
done
$compiler -encoding UTF-8 -d "$out/staged" "$ss/BenchmarkPlan.java" "$ss/BenchmarkRunner.java" "$ss/BenchmarkReport.java" "$ss/BenchmarkSession.java" "$ss/BenchmarkImportGate.java" "$ss/BenchmarkPlanBytes.java" "$ss/StreamingEntryGate.java" "$source/android/src/io/opencore/voxelpreview/StreamingNativeContract.java" "$stage/tests/BenchmarkAndroidContractTest.java" "$here/Replay018Fixtures.java" "$here/Replay019Fixtures.java" "$here/Replay020Fixtures.java" "$source/triage/Replay021LocalFixtures.java" "$source/triage/Replay022LocalFixtures.java" "$source/triage/Replay023LocalFixtures.java" "$source/triage/Replay024LocalFixtures.java"
for mode in valid partial max prescope-start_proof prescope-clock prescope-interrupted prescope-deadline prescope-native_status; do
  java -cp "$out/staged" io.opencore.voxelpreview.Replay018Fixtures "$mode" > "$out/replay018-$mode.json"
  java -cp "$out/staged" io.opencore.voxelpreview.Replay019Fixtures "$mode" > "$out/replay019-$mode.json"
  java -cp "$out/staged" io.opencore.voxelpreview.Replay020Fixtures "$mode" > "$out/replay020-$mode.json"
  java -cp "$out/staged" io.opencore.voxelpreview.Replay021LocalFixtures "$mode" > "$out/replay021-local-$mode.json"
  java -cp "$out/staged" io.opencore.voxelpreview.Replay022LocalFixtures "$mode" > "$out/replay022-local-$mode.json"
  java -cp "$out/staged" io.opencore.voxelpreview.Replay023LocalFixtures "$mode" > "$out/replay023-local-$mode.json"
  java -cp "$out/staged" io.opencore.voxelpreview.Replay024LocalFixtures "$mode" > "$out/replay024-local-$mode.json"
done
python3 -B "$here/replay_parity.py" "$out" "$source/triage" > "$out/replay-cases.ndjson"
NATIVE_PREVIEW_SYNTHETIC_FIXTURES="$out" python3 -B "$source/triage/test_streaming_plan_replay.py"
# Exact unchanged signed production coded encoder, actual Java output,
# not manually transformed envelopes. All fixtures synthetic.
client="$here/../../native-preview-feedback-client"
cmp "$client/ManualFeedback.java" "$prod/ManualFeedback.java"
mkdir "$out/feedback"
$compiler -encoding UTF-8 -d "$out/feedback" "$prod/ManualFeedback.java" "$client/ManualFeedbackTest.java"
java -cp "$out/feedback" io.opencore.voxelpreview.ManualFeedbackTest > "$out/coded.jsonl"

# Optional verified combined 0.22 host JNI/EGL test-only report capture.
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
  corpus="$source/streaming-benchmark-corpus"
  mkdir "$out/corpus" "$out/corpus-reports" "$out/corpus-reports-023" "$out/corpus-reports-024"
  $compiler -encoding UTF-8 -cp "$HOST_JNI_DIR/classes" -d "$out/corpus" "$prod/BenchmarkPlan.java" "$prod/BenchmarkRunner.java" "$prod/BenchmarkReport.java" "$prod/BenchmarkSession.java" "$prod/StreamingNativeContract.java" "$corpus/CorpusTest.java"
  EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$HOST_JNI_DIR" -cp "$out/corpus:$HOST_JNI_DIR/classes" io.opencore.voxelpreview.CorpusTest 0.22.0 "$out/corpus-reports" "$corpus/plans-022/"*.json
  python3 -B "$corpus/validate-corpus-reports.py" 0.22.0 "$corpus/plans-022" "$out/corpus-reports"
  EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$HOST_JNI_DIR" -cp "$out/corpus:$HOST_JNI_DIR/classes" io.opencore.voxelpreview.CorpusTest 0.23.0 "$out/corpus-reports-023" "$corpus/plans-023/"*.json
  python3 -B "$corpus/validate-corpus-reports.py" 0.23.0 "$corpus/plans-023" "$out/corpus-reports-023"
  EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$HOST_JNI_DIR" -cp "$out/corpus:$HOST_JNI_DIR/classes" io.opencore.voxelpreview.CorpusTest 0.24.0 "$out/corpus-reports-024" "$corpus/plans-024/"*.json
  python3 -B "$corpus/validate-corpus-reports.py" 0.24.0 "$corpus/plans-024" "$out/corpus-reports-024"
fi
# Optional local post-release proof against the exact prior schema. The
# current allowlist must differ by the four exact version literals only;
# existing 0.23 positive controls prevent a reject-everything substitute.
if [ -n "${PRE_RELEASE_WORKER_SCHEMA:-}" ]; then
  node --input-type=module - "$PRE_RELEASE_WORKER_SCHEMA" "$here/../src/schema.mjs" "$out" <<'JS'
import assert from'node:assert/strict';import{readFileSync,readdirSync,existsSync}from'node:fs';import{pathToFileURL}from'node:url';import{join}from'node:path';
const priorFile=process.argv[2],nextFile=process.argv[3],dir=process.argv[4];
const before=readFileSync(priorFile,'utf8'),after=readFileSync(nextFile,'utf8'),needle="'0.23.0'].includes(";
assert.equal(before.split(needle).length-1,4);
assert.equal(after,before.replaceAll(needle,"'0.23.0','0.24.0'].includes("));
const{strictJSON,validate,validateSnapshot,validateReplay}=await import(pathToFileURL(priorFile).href);
const wrap=p=>({schema_version:1,event_id:crypto.randomUUID(),kind:p.kind,app_version:p.app_version,payload:p});
const read=f=>strictJSON(readFileSync(join(dir,f),'utf8'));
function denied(fn){try{fn();return false;}catch(_){return true;}}
const oldSnap=read('snapshot023.json'),oldReplay=read('replay023-local-valid.json');
validateSnapshot(oldSnap);validate(wrap(oldSnap));validateReplay(oldReplay);validate(wrap(oldReplay));
let snapshot=0,replay=0,coded=0,host=0,priorCoded=0;
const snap=read('snapshot024.json');assert.equal(snap.app_version,'0.24.0');assert(denied(()=>validateSnapshot(snap))&&denied(()=>validate(wrap(snap))));snapshot++;
for(const f of readdirSync(dir).filter(f=>/^replay024-local-.*\.json$/.test(f))){
 const p=read(f);assert.equal(p.app_version,'0.24.0');assert(denied(()=>validateReplay(p))&&denied(()=>validate(wrap(p))));replay++;
}
const hostDir=join(dir,'corpus-reports-024');
if(existsSync(hostDir)){
 for(const f of readdirSync(hostDir).filter(f=>f.endsWith('.json'))){
  const p=read('corpus-reports-024/'+f);assert.equal(p.app_version,'0.24.0');assert(denied(()=>validateReplay(p))&&denied(()=>validate(wrap(p))));host++;
 }
 assert.equal(host,6);
}
for(const raw of readFileSync(join(dir,'coded.jsonl'),'utf8').trim().split('\n')){
 const e=strictJSON(raw);if(e.app_version==='0.23.0'){validate(e);priorCoded++;}
 if(e.app_version==='0.24.0'){assert(['feedback','crash'].includes(e.kind));assert(denied(()=>validate(e)));coded++;}
}
assert.equal(snapshot,1);assert.equal(replay,8);assert.equal(coded,14);assert.equal(priorCoded,14);
console.log('PASS prior exact Worker denied 0.24 snapshot '+snapshot+', Java replay '+replay+', actual host replay '+host+', coded '+coded+'; 0.23 positive controls; exact four-version-literal diff; no network');
JS
fi
NATIVE_PREVIEW_SYNTHETIC_FIXTURES="$out" node --test "$here/worker.test.mjs"
