#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
state="${1-candidate}"
[[ $# -le 1 ]] || { echo 'usage: run.sh candidate|released' >&2; exit 2; }
case "$state" in candidate|released) ;; *) echo 'exact ingress state required' >&2; exit 2;; esac
out="$(mktemp -d)";trap 'rm -rf "$out"' EXIT
if command -v javac >/dev/null; then javac -encoding UTF-8 -d "$out" "$here/"*.java
else java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -d "$out" "$here/"*.java; fi
java -cp "$out" io.opencore.voxelpreview.ManualFeedbackTest > "$out/events.jsonl"
node --input-type=module - "$here/../native-preview-telemetry/src/schema.mjs" "$out/events.jsonl" "$state" <<'JS'
import {readFileSync} from 'node:fs';import {pathToFileURL} from 'node:url';
const {strictJSON,validate,canonical}=await import(pathToFileURL(process.argv[2]).href);
const state=process.argv[4],released=state==='released';
const rows=readFileSync(process.argv[3],'utf8').trim().split('\n');let n=0,exact22=0,exact23=0,exact24=0,rejected=0,denied24=0;
function denied(e){try{validate(e);return false;}catch(_){return true;}}
for(const row of rows){
 const original=strictJSON(row);
 if(original.app_version==='0.22.0')exact22++;
 if(original.app_version==='0.23.0')exact23++;
 if(original.app_version==='0.24.0')exact24++;
 if(original.app_version==='0.24.0'&&!released){
   if(!denied(original))throw Error('candidate local 0.24 ingress unexpectedly admitted');
   const shape=JSON.parse(row);shape.app_version='0.23.0';validate(strictJSON(JSON.stringify(shape)));denied24++;
 }else{const parsed=validate(original);if(canonical(parsed)!==canonical(validate(strictJSON(row))))throw Error('parity');n++;}
 for(const mutation of [r=>r.app_version='0.25.0',r=>r.app_version=released?'0.24':'0.24.0',r=>r.app_version='0.24.0-beta',r=>r.app_version='0.24.0\n',r=>r.payload.note='private',r=>r.event_id='00000000-0000-0000-0000-000000000000',r=>{if(r.kind==='feedback')r.payload.code='unknown';else r.payload.fatal=!r.payload.fatal;}]){
   const copy=JSON.parse(row);mutation(copy);if(!denied(strictJSON(JSON.stringify(copy))))throw Error('hostile accepted');rejected++;
 }
}
if(n!==(released?112:98)||rejected!==784||exact22!==14||exact23!==14||exact24!==14||denied24!==(released?0:14))throw Error('count '+n+' '+rejected+' '+exact23+' '+denied24);
console.log('PASS '+state+' ingress: '+n+' accepted Java envelopes; '+exact24+' exact candidate 0.24 ('+denied24+' denied), '+rejected+' hostile mutants refused incl future0.25; no network');
JS
