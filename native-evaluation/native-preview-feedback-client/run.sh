#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)";out="$(mktemp -d)";trap 'rm -rf "$out"' EXIT
if command -v javac >/dev/null; then javac -encoding UTF-8 -d "$out" "$here/"*.java
else java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -d "$out" "$here/"*.java; fi
java -cp "$out" io.opencore.voxelpreview.ManualFeedbackTest > "$out/events.jsonl"
node --input-type=module - "$here/../native-preview-telemetry/src/schema.mjs" "$out/events.jsonl" <<'JS'
import {readFileSync} from 'node:fs';import {pathToFileURL} from 'node:url';
const {strictJSON,validate,canonical}=await import(pathToFileURL(process.argv[2]).href);
const rows=readFileSync(process.argv[3],'utf8').trim().split('\n');let n=0;
let rejected=0;
for(const row of rows){
 const parsed=validate(strictJSON(row));if(canonical(parsed)!==canonical(validate(strictJSON(row))))throw Error('parity');n++;
 for(const mutation of [r=>r.app_version='0.19.0',r=>r.payload.note='private',r=>r.event_id='00000000-0000-0000-0000-000000000000',r=>{if(r.kind==='feedback')r.payload.code='unknown';else r.payload.fatal=!r.payload.fatal;}]){
   const copy=JSON.parse(row);mutation(copy);let failed=false;try{validate(strictJSON(JSON.stringify(copy)));}catch(_){failed=true;}if(!failed)throw Error('hostile accepted');rejected++;
 }
}if(rejected!==112)throw Error('hostile count');
if(n!==28)throw Error('count');console.log('PASS 28 actual Java manual event envelopes and 112 hostile mutants checked by exact offline Worker schema; no network');
JS
