#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
android="${1:?explicit staged Android tree}"
src="$android/src/io/opencore/voxelpreview"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -d "$out" "$src/ManualFeedback.java" "$src/FeedbackGate.java" "$src/ExitPolicy.java" "$here/FeedbackGateTest.java"
java -cp "$out" io.opencore.voxelpreview.FeedbackGateTest
java -cp "$out" io.opencore.voxelpreview.FeedbackGateTest json >"$out/events.jsonl"
node --input-type=module - "$here/../../../native-preview-telemetry/src/schema.mjs" "$out/events.jsonl" <<'JS'
import {readFileSync} from 'node:fs';import {pathToFileURL} from 'node:url';
const {strictJSON,validate,canonical}=await import(pathToFileURL(process.argv[2]).href);
const rows=readFileSync(process.argv[3],'utf8').trim().split('\n');let seen=0,bad=0,marker=0,released21=0,released21Marker=0,prospective22=0,prospective22Marker=0;
function denied(e){try{validate(e);return false;}catch(_){return true;}}
for(const row of rows){
  const event=strictJSON(row);
  if(event.kind==='crash'){if(event.payload.error_code!=='prior_run_unclean'||event.payload.fatal!==false||event.payload.component!=='diagnostics')throw Error('misattribution');}
  if(event.app_version==='0.21.0'){released21++;if(event.kind==='crash')released21Marker++;}
  if(event.app_version==='0.22.0'){
    if(!denied(event))throw Error('prospective local 0.22 ingress unexpectedly admitted');
    const shape=JSON.parse(row);shape.app_version='0.21.0';validate(strictJSON(JSON.stringify(shape)));prospective22++;if(event.kind==='crash')prospective22Marker++;
  }else{validate(event);canonical(event);seen++;if(event.kind==='crash')marker++;}
  for(const mutate of [r=>r.app_version='0.23.0',r=>r.app_version='0.22.0',r=>r.app_version='0.22.0-beta',r=>r.app_version='0.21.0-beta',r=>r.payload.note='private',r=>r.event_id='00000000-0000-0000-0000-000000000000',r=>{if(r.kind==='feedback')r.payload.code='unknown';else r.payload.fatal=true;}]) {
    const q=JSON.parse(row);mutate(q);if(!denied(strictJSON(JSON.stringify(q))))throw Error('hostile accepted');bad++;
  }
}
if(seen!==66||marker!==26||bad!==525||released21!==9||released21Marker!==1||prospective22!==9||prospective22Marker!==1)throw Error('count '+seen+' '+marker+' '+bad+' '+released21+' '+released21Marker+' '+prospective22+' '+prospective22Marker);
console.log('PASS '+seen+' released synthetic draft envelopes including '+marker+' nonfatal marker codes and '+released21+' exact unchanged 0.21 incl '+released21Marker+' marker; rejected '+bad+' hostile mutants incl future0.23; '+prospective22+' actual prospective 0.22 local-only drafts incl '+prospective22Marker+' marker ALL ingress denied; no network');
JS
python3 - "$android" "$here/../../../native-preview-feedback-client/ManualFeedback.java" <<'PYTEST'
import pathlib,sys,re,xml.etree.ElementTree as E
p=pathlib.Path(sys.argv[1]);src=p/'src/io/opencore/voxelpreview';ns='{http://schemas.android.com/apk/res/android}';m=E.parse(p/'AndroidManifest.xml').getroot()
version=(m.get(ns+'versionCode'),m.get(ns+'versionName'))
assert version in (('19','0.19.0'),('20','0.20.0'),('21','0.21.0'),('22','0.22.0')) and not m.findall('uses-permission')
activities=m.findall('application/activity');expected={'.LauncherActivity','.MainActivity','.TypedSectionViewerActivity','.StreamingPreviewActivity','.StreamingBenchmarkActivity','.EditableStreamingActivity'}
if version in (('21','0.21.0'),('22','0.22.0')):expected.add('.OriginalScene3DManualActivity')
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
assert all('"'+v+'".equals(v)' in encoder for v in ['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0'])
assert 'else if(gate.prospective())' in j and '0.22.0 本地候选封包' in j and '本应用不发送' in j
assert 'getPackageInfo(c.getPackageName(),0).versionName' in j
assert '"0.23.0".equals(v)' not in encoder
print('PASS exact frozen draft, unchanged-permission manifest, explicit preview/copy/marker/lifecycle/privacy and exact frozen emitting version source gates')
PYTEST
