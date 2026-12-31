#!/bin/sh
set -eu
root=${1:?scratch staged repo}/native-evaluation
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
mkdir "$out/snapshot" "$out/replay"
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
v="$root/voxel-opt";s="$v/streaming-preview-android/src/io/opencore/voxelpreview";a="$v/android/src/io/opencore/voxelpreview";p="$v/streaming-benchmark-android/src/io/opencore/voxelpreview"
cmp "$s/StreamingSnapshot.java" "$a/StreamingSnapshot.java";cmp "$s/StreamingNativeContract.java" "$a/StreamingNativeContract.java"
$compiler -encoding UTF-8 -d "$out/snapshot" "$s/StreamingNativeContract.java" "$s/StreamingRoute.java" "$s/StreamingSnapshot.java" "$s/StreamingInput.java" "$s/StreamingEntryGate.java" "$v/streaming-preview-android/tests/StreamingRouteContractTest.java" "$v/triage/Snapshot021LocalFixtures.java"
java -cp "$out/snapshot" io.opencore.voxelpreview.Snapshot021LocalFixtures > "$out/snapshot-021.json"
$compiler -encoding UTF-8 -d "$out/replay" "$p/BenchmarkPlan.java" "$p/BenchmarkRunner.java" "$p/BenchmarkReport.java" "$p/BenchmarkSession.java" "$p/BenchmarkImportGate.java" "$p/BenchmarkPlanBytes.java" "$p/StreamingEntryGate.java" "$a/StreamingNativeContract.java" "$v/streaming-benchmark-android/tests/BenchmarkAndroidContractTest.java" "$v/triage/Replay021LocalFixtures.java"
for mode in valid max partial prescope-start_proof prescope-clock prescope-interrupted prescope-deadline prescope-native_status; do
  java -cp "$out/replay" io.opencore.voxelpreview.Replay021LocalFixtures "$mode" > "$out/replay-021-$mode.json"
done
python3 -B - "$v/triage" "$out" <<'PY'
from pathlib import Path
import json,sys
sys.path.insert(0,sys.argv[1]);import streaming_snapshot as s,streaming_plan_replay as p
root=Path(sys.argv[2]);snap=json.loads((root/'snapshot-021.json').read_text());assert s.parse(snap)[0][0]=='0.21.0'
rows=list(root.glob('replay-021-*.json'));assert len(rows)==8
for f in rows:assert p.parse(json.loads(f.read_text())).key[0]=='0.21.0'
PY
node --input-type=module - "$root/native-preview-telemetry/src/schema.mjs" "$out" <<'JS'
import{readFileSync,readdirSync}from'node:fs';import{pathToFileURL}from'node:url';import{join}from'node:path';
const {strictJSON,validate,validateSnapshot,validateReplay}=await import(pathToFileURL(process.argv[2]).href);
const dir=process.argv[3],files=readdirSync(dir).filter(x=>x.endsWith('.json'));
function denied(fn){try{fn();return false;}catch(_){return true;}}
let n=0;
for(const f of files){
 const row=strictJSON(readFileSync(join(dir,f),'utf8'));
 if(row.app_version!=='0.21.0')throw Error('candidate source version');
 const check=row.kind==='streaming_preview_snapshot'?validateSnapshot:validateReplay;
 if(!denied(()=>check(row))||!denied(()=>validate({schema_version:1,event_id:crypto.randomUUID(),kind:row.kind,app_version:row.app_version,payload:row})))throw Error('candidate ingress unexpectedly admitted');
 n++;
}
if(n!==9)throw Error('count');
console.log('PASS '+n+' actual Java 0.21 local snapshot/replay candidates accepted by candidate-local offline parser and rejected by unchanged released Worker payload+envelope schema, no network');
JS
