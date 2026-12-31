#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)";out="$(mktemp -d)";trap 'rm -rf "$out"' EXIT
if command -v javac >/dev/null; then javac -encoding UTF-8 -d "$out" "$here/"*.java
else java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -d "$out" "$here/"*.java; fi
java -cp "$out" io.opencore.voxelpreview.ManualFeedbackTest > "$out/events.jsonl"
node --input-type=module - "$here/../native-preview-telemetry/src/schema.mjs" "$out/events.jsonl" <<'JS'
import {readFileSync} from 'node:fs';import {pathToFileURL} from 'node:url';
const {strictJSON,validate,canonical}=await import(pathToFileURL(process.argv[2]).href);
const rows=readFileSync(process.argv[3],'utf8').trim().split('\n');let n=0,released21=0,rejected=0,prospective22=0;
function denied(e){try{validate(e);return false;}catch(_){return true;}}
for(const row of rows){
 const original=strictJSON(row);
 if(original.app_version==='0.21.0')released21++;
 if(original.app_version==='0.22.0'){
   if(!denied(original))throw Error('prospective local 0.22 ingress unexpectedly admitted');
   // Shape-only synthetic older-version projection; never relabel emitted draft or send anything.
   const shape=JSON.parse(row);shape.app_version='0.21.0';validate(strictJSON(JSON.stringify(shape)));prospective22++;
 }else{const parsed=validate(original);if(canonical(parsed)!==canonical(validate(strictJSON(row))))throw Error('parity');n++;}
 for(const mutation of [r=>r.app_version='0.23.0',r=>r.app_version='0.22.0',r=>r.app_version='0.22.0-beta',r=>r.app_version='0.21.0-beta',r=>r.payload.note='private',r=>r.event_id='00000000-0000-0000-0000-000000000000',r=>{if(r.kind==='feedback')r.payload.code='unknown';else r.payload.fatal=!r.payload.fatal;}]){
   const copy=JSON.parse(row);mutation(copy);if(!denied(strictJSON(JSON.stringify(copy))))throw Error('hostile accepted');rejected++;
 }
}
if(n!==70||rejected!==588||released21!==14||prospective22!==14)throw Error('count '+n+' '+rejected+' '+released21+' '+prospective22);
console.log('PASS '+n+' released Java envelopes including '+released21+' exact unchanged 0.21, '+rejected+' hostile mutants refused incl future0.23; '+prospective22+' actual prospective 0.22 drafts ALL ingress denied; no network');
JS
