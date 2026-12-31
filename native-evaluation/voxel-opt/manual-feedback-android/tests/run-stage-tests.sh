#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
android="${1:?explicit staged Android tree}"
state="${2-candidate}"
[ "$#" -le 2 ] || { echo "usage: run-stage-tests.sh ANDROID_TREE candidate|released" >&2; exit 2; }
case "$state" in candidate|released) ;; *) echo "exact ingress state required" >&2; exit 2;; esac
src="$android/src/io/opencore/voxelpreview"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -d "$out" "$src/ManualFeedback.java" "$src/FeedbackGate.java" "$src/ExitPolicy.java" "$here/FeedbackGateTest.java"
java -cp "$out" io.opencore.voxelpreview.FeedbackGateTest
java -cp "$out" io.opencore.voxelpreview.FeedbackGateTest json >"$out/events.jsonl"
node --input-type=module - "$here/../../../native-preview-telemetry/src/schema.mjs" "$out/events.jsonl" "$state" <<'JS'
import {readFileSync} from 'node:fs';import {pathToFileURL} from 'node:url';
const {strictJSON,validate,canonical}=await import(pathToFileURL(process.argv[2]).href);
const state=process.argv[4],released=state==='released';
const rows=readFileSync(process.argv[3],'utf8').trim().split('\n');let seen=0,bad=0,marker=0,exact21=0,exact21Marker=0,exact22=0,exact22Marker=0,exact23=0,exact23Marker=0,exact24=0,exact24Marker=0,denied24=0;
function denied(e){try{validate(e);return false;}catch(_){return true;}}
for(const row of rows){
  const event=strictJSON(row);
  if(event.kind==='crash'){if(event.payload.error_code!=='prior_run_unclean'||event.payload.fatal!==false||event.payload.component!=='diagnostics')throw Error('misattribution');}
  if(event.app_version==='0.21.0'){exact21++;if(event.kind==='crash')exact21Marker++;}
  if(event.app_version==='0.22.0'){exact22++;if(event.kind==='crash')exact22Marker++;}
  if(event.app_version==='0.23.0'){exact23++;if(event.kind==='crash')exact23Marker++;}
  if(event.app_version==='0.24.0'){exact24++;if(event.kind==='crash')exact24Marker++;}
  if(event.app_version==='0.24.0'&&!released){
    if(!denied(event))throw Error('candidate local 0.24 ingress unexpectedly admitted');
    const shape=JSON.parse(row);shape.app_version='0.23.0';validate(strictJSON(JSON.stringify(shape)));denied24++;
  }else{const parsed=validate(event);if(canonical(parsed)!==canonical(validate(strictJSON(row))))throw Error('canonical parity');seen++;if(event.kind==='crash')marker++;}
  for(const mutate of [r=>r.app_version='0.25.0',r=>r.app_version=released?'0.24':'0.24.0',r=>r.app_version='0.24.0-beta',r=>r.app_version='0.21.0-beta',r=>r.payload.note='private',r=>r.event_id='00000000-0000-0000-0000-000000000000',r=>{if(r.kind==='feedback')r.payload.code='unknown';else r.payload.fatal=true;}]) {
    const q=JSON.parse(row);mutate(q);if(!denied(strictJSON(JSON.stringify(q))))throw Error('hostile accepted');bad++;
  }
}
if(seen!==(released?93:84)||marker!==(released?29:28)||bad!==651||exact21!==9||exact21Marker!==1||exact22!==9||exact22Marker!==1||exact23!==9||exact23Marker!==1||exact24!==9||exact24Marker!==1||denied24!==(released?0:9))throw Error('count '+seen+' '+marker+' '+bad+' '+exact21+' '+exact21Marker+' '+exact22+' '+exact22Marker+' '+denied24);
console.log('PASS '+state+' ingress: '+seen+' accepted synthetic draft envelopes including '+marker+' nonfatal marker codes; 9 exact 0.21 incl1 marker, 9 exact unchanged 0.22 incl1 marker, 9 exact unchanged 0.23 incl1 marker, 9 exact candidate 0.24 incl1 marker ('+denied24+' denied); rejected '+bad+' hostile mutants incl future0.25; no network');
JS
python3 - "$android" "$here/../../../native-preview-feedback-client/ManualFeedback.java" <<'PYTEST'
import pathlib,sys,re,xml.etree.ElementTree as E
p=pathlib.Path(sys.argv[1]);src=p/'src/io/opencore/voxelpreview';ns='{http://schemas.android.com/apk/res/android}';m=E.parse(p/'AndroidManifest.xml').getroot()
version=(m.get(ns+'versionCode'),m.get(ns+'versionName'))
assert version in (('19','0.19.0'),('20','0.20.0'),('21','0.21.0'),('22','0.22.0'),('23','0.23.0'),('24','0.24.0')) and not m.findall('uses-permission')
activities=m.findall('application/activity');expected={'.LauncherActivity','.MainActivity','.TypedSectionViewerActivity','.StreamingPreviewActivity','.StreamingBenchmarkActivity','.EditableStreamingActivity'}
if version in (('21','0.21.0'),('22','0.22.0'),('23','0.23.0'),('24','0.24.0')):expected.add('.OriginalScene3DManualActivity')
if version in (('23','0.23.0'),('24','0.24.0')):expected.add('.EditableScene3DManualActivity')
assert len(activities)==len(expected) and {x.get(ns+'name') for x in activities}==expected
assert [x.get(ns+'name') for x in activities if x.get(ns+'exported')=='true']==['.LauncherActivity']
assert all(x.get(ns+'exported')=='false' and not x.findall('intent-filter') for x in activities if x.get(ns+'name')!='.LauncherActivity')
assert (src/'ManualFeedback.java').read_bytes()==pathlib.Path(sys.argv[2]).read_bytes()
l=(src/'LauncherActivity.java').read_text();j=(src/'FeedbackPanel.java').read_text();g=(src/'FeedbackGate.java').read_text()
assert 'feedbackPanel=new FeedbackPanel(this);content.addView(feedbackPanel.view())' in l
assert 'feedbackPanel.foreground(false)' in l and 'feedbackPanel.destroy()' in l and 'feedbackPanel.foreground(resumed&&focus' in l
assert j.count('app.requestLatest(')==1 and 'evidence.setOnClickListener(v->readEvidence())' in j and j.index('gate.beginEvidence()')<j.index('app.requestLatest(')
assert 'gate.exactEvidence(ticket)' in j and 'gate.authorizeCopy(chosen,System.currentTimeMillis())' in j and j.index('gate.authorizeCopy(')<j.index('clipboard.setPrimaryClip(')
assert 'copy.setOnClickListener(v->copy())' in j and 'copy.setEnabled(a&&gate.canConfirm(chosen))' in j
assert 'ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN' in g and 'ManualFeedback.CrashEvidence.JAVA_UNCAUGHT' not in g
for token in ['java.net','HttpURLConnection','INTERNET','getTrace','getProcessName','getPath','SharedPreferences','EditText','FileOutputStream','System.log','Log.']:
    assert token not in j+g
encoder=(src/'ManualFeedback.java').read_text()
assert 'ManualFeedback.supportsLocalVersion(version)' in g and 'ManualFeedback.prospectiveLocalVersion(version)' in g
assert all('"'+v+'".equals(v)' in encoder for v in ['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0','0.24.0'])
assert 'else if(gate.prospective())' in j and '0.24.0 本地候选封包' in j and '本应用不发送' in j
assert 'getPackageInfo(c.getPackageName(),0).versionName' in j
assert '"0.25.0".equals(v)' not in encoder
print('PASS exact frozen draft, unchanged-permission manifest, explicit preview/copy/marker/lifecycle/privacy and exact frozen emitting version source gates')
PYTEST
