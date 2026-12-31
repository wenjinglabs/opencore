#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${JAVAC:?verified compiler}" "${ANDROID_JAR:?verified SDK35 platform jar}"
out="$(mktemp -d)"; trap 'rm -rf "$out"' EXIT
"$JAVAC" -encoding UTF-8 -source 8 -target 8 -cp "$ANDROID_JAR" -d "$out" "$here/PhoneProcessBoundary.java" "$here/AndroidPhoneProcessReader.java" "$here/PhoneProcessBoundaryTest.java"
java -cp "$out" io.opencore.voxelpreview.PhoneProcessBoundaryTest >"$out/java.txt"
cat "$out/java.txt"
tail -n 1 "$out/java.txt" >"$out/report.json"
python3 -B "$here/test_parser.py" "$out/report.json"
# Existing actual Worker schema must continue to reject this shape, even
# when wrapped as an existing coded report. No requests or network.
node --input-type=module - "$here/../native-preview-telemetry/src/schema.mjs" "$out/report.json" <<'JS'
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
const {validate,strictJSON}=await import(pathToFileURL(process.argv[2]).href);
const report=JSON.parse(readFileSync(process.argv[3],'utf8'));
let rejected=0;
for(const version of ['0.22.0','0.23.0','0.24.0']){
 for(const kind of ['phone_process_boundaries','feedback','crash','streaming_preview_snapshot','streaming_plan_replay']){
  const envelope={schema_version:1,event_id:crypto.randomUUID(),app_version:version,kind,payload:report};
  let ok=false;try{validate(strictJSON(JSON.stringify(envelope)));ok=true;}catch(_){}
  if(ok)throw Error('unreviewed process metrics entered a legacy schema');
  rejected++;
 }
}
console.log('PASS '+rejected+' unreviewed process-metric payload envelopes denied by local schema; no network');
JS
