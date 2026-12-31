#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
src="$here/../android/src/io/opencore/voxelpreview"
host="${HOST_JNI_DIR:?actual canonical host JNI build}"
[ "$#" -le 1 ] || { echo "one exact reviewed version required" >&2; exit 2; }
version="${1-0.18.0}"
case "$version" in 0.18.0) plans="$here/plans";; 0.19.0) plans="$here/plans-019";; 0.20.0) plans="$here/plans-020";; 0.21.0) plans="$here/plans-021";; 0.22.0) plans="$here/plans-022";; 0.23.0) plans="$here/plans-023";; 0.24.0) plans="$here/plans-024";; *) echo "exact reviewed version required" >&2;exit 2;; esac
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT
if command -v javac >/dev/null; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -cp "$host/classes" -d "$out" "$src/BenchmarkPlan.java" "$src/BenchmarkRunner.java" "$src/BenchmarkReport.java" "$src/BenchmarkSession.java" "$src/StreamingNativeContract.java" "$here/CorpusTest.java"
mkdir "$out/reports"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$host" -cp "$out:$host/classes" io.opencore.voxelpreview.CorpusTest "$version" "$out/reports" "$plans"/*.json
python3 -B "$here/validate-corpus-reports.py" "$version" "$plans" "$out/reports"
# Optional candidate-only gate, never a real request or Worker deployment.
if [ -n "${CANDIDATE_WORKER_SCHEMA:-}" ]; then
  case "$version" in 0.21.0|0.22.0|0.23.0|0.24.0) :;; *) exit 2;; esac
  node --input-type=module - "$CANDIDATE_WORKER_SCHEMA" "$out/reports" "$version" <<'JS'
import{readFileSync,readdirSync}from'node:fs';import{pathToFileURL}from'node:url';import{join}from'node:path';
const{strictJSON,validate,validateReplay}=await import(pathToFileURL(process.argv[2]).href);
const dir=process.argv[3],version=process.argv[4],files=readdirSync(dir).filter(f=>f.endsWith('.json'));
function denied(fn){try{fn();return false;}catch(_){return true;}}
if(files.length!==6)throw Error('candidate fixture count');
for(const f of files){
 const row=strictJSON(readFileSync(join(dir,f),'utf8'));
 if(row.app_version!==version||!denied(()=>validateReplay(row))||!denied(()=>validate({schema_version:1,event_id:crypto.randomUUID(),kind:'streaming_plan_replay',app_version:row.app_version,payload:row})))throw Error('unreleased candidate ingress accepted');
}
console.log('PASS 6 exact candidate host replay reports denied by unchanged Worker payload and envelope; no network');
JS
fi
