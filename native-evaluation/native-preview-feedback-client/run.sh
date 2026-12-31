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
 if(original.app_version==='0.20.0'){
   if(!denied(original))throw Error('unreleased ingress opened before verification');
   // Shape oracle only: test a separate synthetic fixture against the
   // existing released contract, never rewrite the actual local draft.
   const shape=JSON.parse(row);shape.app_version='0.19.0';validate(strictJSON(JSON.stringify(shape)));
   if(original.app_version!=='0.20.0')throw Error('emitter version changed');
   prospective++;
   continue;
 }
 const parsed=validate(original);if(canonical(parsed)!==canonical(validate(strictJSON(row))))throw Error('parity');n++;
 for(const mutation of [r=>r.app_version='0.20.0',r=>r.payload.note='private',r=>r.event_id='00000000-0000-0000-0000-000000000000',r=>{if(r.kind==='feedback')r.payload.code='unknown';else r.payload.fatal=!r.payload.fatal;}]){
   const copy=JSON.parse(row);mutation(copy);if(!denied(strictJSON(JSON.stringify(copy))))throw Error('hostile accepted');rejected++;
 }
}
if(n!==42||rejected!==168||prospective!==14)throw Error('count '+n+' '+rejected+' '+prospective);
console.log('PASS '+n+' released Java envelopes and '+rejected+' hostile mutants; '+prospective+' exact prospective local 0.20 shape drafts, all rejected by unchanged pre-release Worker ingress; no network');
JS
