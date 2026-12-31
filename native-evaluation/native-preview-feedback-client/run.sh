#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)";out="$(mktemp -d)";trap 'rm -rf "$out"' EXIT
if command -v javac >/dev/null; then javac -encoding UTF-8 -d "$out" "$here/"*.java
else java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -d "$out" "$here/"*.java; fi
java -cp "$out" io.opencore.voxelpreview.ManualFeedbackTest > "$out/events.jsonl"
node --input-type=module - "$here/../native-preview-telemetry/src/schema.mjs" "$out/events.jsonl" <<'JS'
import {readFileSync} from 'node:fs';import {pathToFileURL} from 'node:url';
const {strictJSON,validate,canonical}=await import(pathToFileURL(process.argv[2]).href);
const rows=readFileSync(process.argv[3],'utf8').trim().split('\n');let n=0,prospective=0,rejected=0;
function denied(e){try{validate(e);return false;}catch(_){return true;}}
for(const row of rows){
 const original=strictJSON(row);
 if(original.app_version==='0.21.0'){
   if(!denied(original))throw Error('prospective ingress opened before signed release verification');
   // Separate test-only shape oracle against the current released payload
   // contract. Never alter the actual local event or the ingress allowlist.
   const shape=JSON.parse(row);shape.app_version='0.20.0';validate(strictJSON(JSON.stringify(shape)));
   const future=JSON.parse(row);future.app_version='0.22.0';if(!denied(strictJSON(JSON.stringify(future))))throw Error('future ingress');
   if(original.app_version!=='0.21.0')throw Error('emitter version changed');
   prospective++;
   continue;
 }
 const parsed=validate(original);if(canonical(parsed)!==canonical(validate(strictJSON(row))))throw Error('parity');n++;
 for(const mutation of [r=>r.app_version='0.21.0',r=>r.app_version='0.22.0',r=>r.payload.note='private',r=>r.event_id='00000000-0000-0000-0000-000000000000',r=>{if(r.kind==='feedback')r.payload.code='unknown';else r.payload.fatal=!r.payload.fatal;}]){
   const copy=JSON.parse(row);mutation(copy);if(!denied(strictJSON(JSON.stringify(copy))))throw Error('hostile accepted');rejected++;
 }
}
if(n!==56||rejected!==280||prospective!==14)throw Error('count '+n+' '+rejected+' '+prospective);
console.log('PASS '+n+' released Java envelopes and '+rejected+' hostile mutants; '+prospective+' exact prospective local 0.21 shape drafts ALL denied by unchanged release Worker, future0.22 denied; no network');
JS
