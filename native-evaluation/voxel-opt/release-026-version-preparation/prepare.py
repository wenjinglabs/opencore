#!/usr/bin/env python3
"""Prospective .26 source-only original-ID, exact approved 88 Java continuous base."""
from pathlib import Path
import sys,json,hashlib,shutil
r=Path(__file__).resolve().parent;ne=r.parent.parent;repo=ne.parent
if len(sys.argv)!=4:raise SystemExit("prepare.py <exact .25 continuous Android> <exact prior .25 version-stage including overlay> <empty outside scratch>")
base,prev,out=map(lambda p:Path(p).resolve(),sys.argv[1:])
if any(out.is_relative_to(p) or p.is_relative_to(out) for p in (repo,base,prev)):raise SystemExit("separate outside scratch only")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty outside scratch only")
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def pin(p,h):
 if not p.is_file() or p.is_symlink() or sha(p)!=h:raise SystemExit("pin mismatch "+str(p))
def entries(p):return dict((n,h) for h,n in (line.split("  ",1) for line in p.read_text().splitlines()))
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit("expected unique "+a[:80]+" got "+str(s.count(a)))
 return s.replace(a,b)
review=ne/"release-025-class-allowlist"
pin(review/"SHA256SUMS","0aa7c9354c6787d5ff65a822d9ea7adc986d5d04ab75a6fffbc09480ab801fdc")
pin(review/"reviewed-sources.sha256","2d09a9f81e8bee731d1be4f7478875ff62a5471d1ae2315853dbe4ca2c716308")
cont=ne/"multi-y-finite-interactive-android/results"
pin(cont/"SHA256SUMS","ae3c6edb36c889e60704bd06b208c6f978d9491da7fcd8736ea1dad4ef1d96c0")
for n,h in entries(cont/"SHA256SUMS").items():pin(cont.parent/n,h)
pin(cont/"gate.json","95060e65d1e6b36bb55754d2067c1a44847f79a62feeda80c5ebf7273be200fd")
g=json.loads((cont/"gate.json").read_text());expected={"src/"+n:h for n,h in entries(review/"reviewed-sources.sha256").items()}
expected.update(g["added"]);expected.update({n:x["new"] for n,x in g["changed"].items()})
actual={str(f.relative_to(base)):f for f in (base/"src").rglob("*.java") if f.is_file()}
if len(expected)!=88 or set(expected)!=set(actual):raise SystemExit("exact88 reviewed continuous Java paths only")
for n,h in expected.items():pin(actual[n],h)
pin(base/"AndroidManifest.xml","9934ea07bcecb91ea5c7fc206cae3420dd2f243563079e95f75dcd1c53271701")
# Prior exact candidate-only overlay not applied to production: preserve all
# .25 local validation/fixtures and earlier released .24 Worker baseline.
prior=r.parent/"release-025-version-preparation/results"
pin(prior/"SHA256SUMS","0f9c683c878201357d872b17f445f874eeea17fcf7be718887f7ae20bc420485")
for n,h in entries(prior/"SHA256SUMS").items():pin(prior.parent/n,h)
pin(prior/"gate.json","d806e3f287092c2e0fee672a27708e984b1e50e7ffee1965636152249d7861c4")
pin(prev/"gate.json",sha(prior/"gate.json"))
g0=json.loads((prev/"gate.json").read_text());px=prev/"overlay"
if {str(f.relative_to(px))for f in px.rglob("*")if f.is_file()}!=set(g0["overlay"]):raise SystemExit("exact prior 21-file overlay only")
for n,x in g0["overlay"].items():
 pin(px/n,x["new"])
 if x["old"] is None:
  if (repo/n).exists():raise SystemExit("candidate local fixture unexpectedly already tracked "+n)
 else:pin(repo/n,x["old"])
for n,h in g0["worker"].items():pin(repo/n,h)
android=out/"android";shutil.copytree(base,android)
p=Path("src/io/opencore/voxelpreview")
m=android/"AndroidManifest.xml"
m.write_text(once(once(m.read_text(),'android:versionCode="25"','android:versionCode="26"'),'android:versionName="0.25.0"','android:versionName="0.26.0"'))
def encoder(s):
 return once(once(once(s,"// 0.25.0 is the explicitly reviewed prospective local-only candidate.","// 0.26.0 is the explicitly reviewed prospective local-only candidate."),'return "0.25.0".equals(v);','return "0.26.0".equals(v);'),'||"0.24.0".equals(v)||prospectiveLocalVersion(v);','||"0.24.0".equals(v)||"0.25.0".equals(v)||prospectiveLocalVersion(v);')
def panel(s):return once(s,"0.25.0 本地候选封包","0.26.0 本地候选封包")
for n,fn in (("ManualFeedback.java",encoder),("FeedbackPanel.java",panel)):
 q=android/p/n;q.write_text(fn(q.read_text()))
overlay=out/"overlay";shutil.copytree(px,overlay)
def mod(path,fn):
 n=Path("native-evaluation")/path;q=overlay/n
 if str(n) not in g0["overlay"]:raise SystemExit("not previous pinned overlay "+str(n))
 q.write_text(fn(q.read_text()))
def add(path,priorpath,fn):
 a=Path("native-evaluation")/path;b=Path("native-evaluation")/priorpath
 if (repo/a).exists() or (overlay/a).exists():raise SystemExit("new fixture exists")
 (overlay/a).write_text(fn((px/b).read_text()))
for path,fn in (("native-preview-feedback-client/ManualFeedback.java",encoder),("voxel-opt/manual-feedback-android/src/io/opencore/voxelpreview/ManualFeedback.java",encoder),("voxel-opt/manual-feedback-android/src/io/opencore/voxelpreview/FeedbackPanel.java",panel)):
 mod(path,fn)
 assert (overlay/"native-evaluation"/path).read_bytes()==(android/p/Path(path).name).read_bytes()
def feedback_test(s):
 s=s.replace('"0.26.0"','"0.27.0"')
 s=s.replace('"0.25","0.25.0-beta","0.25.0\\n"','"0.26","0.26.0-beta","0.26.0\\n","0.25","0.25.0-beta","0.25.0\\n"')
 return s.replace('"0.24.0","0.25.0"})','"0.24.0","0.25.0","0.26.0"})').replace('equals("0.25.0"))','equals("0.26.0"))')
mod("native-preview-feedback-client/ManualFeedbackTest.java",feedback_test)
mod("voxel-opt/manual-feedback-android/tests/FeedbackGateTest.java",feedback_test)
# Both .25 and .26 are local emitting versions and NOT released Worker
# versions. No relabel/shim/routing or ingress widening. Candidate-only
# wrappers explicitly deny both, preserving actual old through .24 only.
def version_gate(s):
 s=s.replace("('25','0.25.0'))","('25','0.25.0'),('26','0.26.0'))")
 return once(s,"if version==('25','0.25.0'):expected.add('.FiniteScene3DManualActivity')","if version in (('25','0.25.0'),('26','0.26.0')):expected.add('.FiniteScene3DManualActivity')")
def feedback_script(s,ui=False):
 # This checkpoint is only for *current* released .24 Worker. Do not
 # offer a released switch that pretends either Next app version admitted.
 s=s.replace("state=process.argv[4],released=state==='released';","state=process.argv[4];if(state!=='candidate')throw Error('current released .24 receiver only');")
 s=s.replace("r.app_version='0.26.0'","r.app_version='0.27.0'").replace("released?'0.25':'0.25.0'","'0.26.0'").replace("r.app_version='0.25.0-beta'","r.app_version='0.26.0-beta'").replace("r.app_version='0.25.0\\n'","r.app_version='0.26.0\\n'")
 s=s.replace("future0.26","future0.27")
 if ui:
  s=once(s,"exact25Marker=0,denied25=0","exact25Marker=0,exact26=0,exact26Marker=0,denied25=0,denied26=0")
  s=once(s,"  if(event.app_version==='0.25.0'&&!released){","  if(event.app_version==='0.26.0'){exact26++;if(event.kind==='crash')exact26Marker++;}\n  if(event.app_version==='0.25.0'){")
  s=once(s,"    denied25++;\n  }else{","    denied25++;\n  }else if(event.app_version==='0.26.0'){\n    if(!denied(event))throw Error('candidate local 0.26 admitted');denied26++;\n  }else{")
  s=once(s,"seen!==(released?102:93)||marker!==(released?30:29)||bad!==714","seen!==93||marker!==29||bad!==777")
  s=once(s,"denied25!==(released?0:9)","exact26!==9||exact26Marker!==1||denied25!==9||denied26!==9")
  s=s.replace("9 exact candidate 0.25 incl1 marker ('+denied25+' denied)","9 exact local 0.25 incl1 marker ('+denied25+' denied), 9 exact candidate 0.26 incl1 marker ('+denied26+' denied)")
  s=version_gate(s)
  s=once(s,"'0.23.0','0.24.0','0.25.0'])","'0.23.0','0.24.0','0.25.0','0.26.0'])")
  s=s.replace("0.25.0 本地候选封包","0.26.0 本地候选封包").replace('\'"0.26.0".equals(v)\' not in encoder','\'"0.27.0".equals(v)\' not in encoder')
 else:
  s=once(s,"exact25=0,rejected=0,denied25=0","exact25=0,exact26=0,rejected=0,denied25=0,denied26=0")
  s=once(s," if(original.app_version==='0.25.0'&&!released){"," if(original.app_version==='0.26.0')exact26++;\n if(original.app_version==='0.25.0'){")
  s=once(s,"   denied25++;\n }else{","   denied25++;\n }else if(original.app_version==='0.26.0'){\n   if(!denied(original))throw Error('candidate local 0.26 admitted');denied26++;\n }else{")
  s=once(s,"n!==(released?126:112)||rejected!==882","n!==112||rejected!==980")
  s=once(s,"denied25!==(released?0:14)","exact26!==14||denied25!==14||denied26!==14")
  s=once(s,"'+exact25+' exact candidate 0.25 ('+denied25+' denied)","'+exact25+' exact local 0.25 ('+denied25+' denied), '+exact26+' exact candidate 0.26 ('+denied26+' denied)")
 return s
mod("native-preview-feedback-client/run.sh",feedback_script)
mod("voxel-opt/manual-feedback-android/tests/run-stage-tests.sh",lambda s:feedback_script(s,True))
for f in ("streaming-benchmark-android","streaming-editable-ui-android"):mod("voxel-opt/"+f+"/tests/run-stage-tests.sh",version_gate)
for f in ("triage.py","sustained_triage.py","streaming_snapshot.py","streaming_plan_replay.py"):
 mod("voxel-opt/triage/"+f,lambda s:s.replace('"0.25.0"','"0.25.0","0.26.0"'))
for kind in ("Snapshot","Replay"):
 add("voxel-opt/triage/"+kind+"026LocalFixtures.java","voxel-opt/triage/"+kind+"025LocalFixtures.java",lambda s:s.replace("025LocalFixtures","026LocalFixtures").replace("0.25","0.26"))
def rolling(s):
 s=s.replace('"0.26.0"','"0.27.0"').replace('"0.24.0","0.25.0")','"0.24.0","0.25.0","0.26.0")')
 return once(s,'        self.assert_bad(dict(finite25,report_schema_version=1))','        self.assert_bad(dict(finite25,report_schema_version=1))\n        finite26=perf(version="0.26.0",storage="finite_nwp1",path="finite_baseline")\n        self.assertEqual(t.parse_perf(finite26).key[:3],("0.26.0","finite_nwp1","finite_baseline"))\n        self.assert_bad(dict(finite26,app_version="0.27.0"))\n        self.assert_bad(dict(finite26,report_schema_version=1))')
mod("voxel-opt/triage/test_triage.py",rolling)
def sustained(s):
 s=s.replace('"0.26.0"','"0.27.0"');s=once(s,"cls.candidate25_rows=None","cls.candidate25_rows=None;cls.candidate26_rows=None")
 a=s.index("            cls.candidate25_rows=encode");b=s.index("    def test_candidate_local_021",a)
 s=s[:b]+s[a:b].replace("candidate25","candidate26").replace("0.25.0","0.26.0")+s[b:]
 a=s.index("    def test_candidate_local_025");b=s.index("    def test_actual_encoder",a)
 return s[:b]+s[a:b].replace("025_actual","026_actual").replace("candidate25","candidate26").replace("0.25.0","0.26.0").replace("candidate24_rows[0]","candidate25_rows[0]")+s[b:]
mod("voxel-opt/triage/test_sustained_triage.py",sustained)
def snap(s):
 s=s.replace('"0.26.0"','"0.27.0"')
 s=once(s,'str(Path(__file__).with_name("Snapshot025LocalFixtures.java"))],','str(Path(__file__).with_name("Snapshot025LocalFixtures.java")),str(Path(__file__).with_name("Snapshot026LocalFixtures.java"))],')
 a=s.index("            cls.candidate25=");b=s.index("    def test_exact_actual_java",a)
 s=s[:b]+s[a:b].replace("candidate25","candidate26").replace("Snapshot025","Snapshot026")+s[b:]
 return once(s,'        self.assertNotEqual(key24,key25)','        self.assertNotEqual(key24,key25)\n        key26,_,_=s.parse(self.candidate26);self.assertEqual(key26,("0.26.0",30,"all_rebuilt"))\n        self.assertNotEqual(key25,key26)\n        with self.assertRaises(Invalid):s.parse(dict(self.candidate26,app_version="0.27.0"))\n        with self.assertRaises(Invalid):s.parse(dict(self.candidate26,kind="owned_egl_operation_window"))')
mod("voxel-opt/triage/test_streaming_snapshot.py",snap)
def replay(s):
 s=s.replace('"0.26.0"','"0.27.0"')
 s=once(s,'(Path(external)/"replay025-local-valid.json").is_file():','(Path(external)/"replay025-local-valid.json").is_file() and (Path(external)/"replay026-local-valid.json").is_file():')
 s=once(s,'str(Path(__file__).with_name("Replay025LocalFixtures.java"))],','str(Path(__file__).with_name("Replay025LocalFixtures.java")),str(Path(__file__).with_name("Replay026LocalFixtures.java"))],')
 a=s.index("            run25=subprocess.run");b=s.index("    def test_exact_018",a)
 s=s[:b]+s[a:b].replace("run25","run26").replace("Replay025","Replay026").replace("replay025","replay026")+s[b:]
 a=s.index("    def test_exact_025");b=s.index("    def ",a+8)
 return s[:b]+s[a:b].replace("exact_025","exact_026").replace("replay025","replay026").replace("r25","r26").replace("x25","x26").replace("0.25.0","0.26.0").replace("replay024","replay025").replace("x24","x25")+s[b:]
mod("voxel-opt/triage/test_streaming_plan_replay.py",replay)
# Prior Worker test-only fixture denial extended, production Worker exact.
def worker_test(s):
 s=once(s,"let candidate25=0;","let candidate25=0,candidate26=0;")
 s=once(s,"  validate(e);\n  assert(['0.17.0'","  if(e.app_version==='0.26.0'){\n   const before=rows(db);assert.throws(()=>validate(e));\n   const r=await post(env,line);assert.equal(r.status,400);assert.equal(rows(db),before);candidate26++;continue;\n  }\n  validate(e);\n  assert(['0.17.0'")
 s=once(s,"assert.equal(candidate25,14);assert.equal(rows(db),112)","assert.equal(candidate25,14);assert.equal(candidate26,14);assert.equal(rows(db),112)")
 s=once(s,"actual candidate .25 and owned EGL refused","actual candidates .25/.26 and owned EGL refused")
 return s.replace("14 actual candidate .25 denied","14 actual .25 +14 actual .26 denied")
mod("native-preview-telemetry/test/worker.test.mjs",worker_test)
mod("voxel-opt/streaming-benchmark-corpus/validate-corpus-reports.py",lambda s:s.replace("'0.26.0'","'0.27.0'").replace("0.26 refused","0.27 refused"))
def files(d):return {str(f.relative_to(d)):sha(f) for f in d.rglob("*")if f.is_file()}
x,y=files(base),files(android);allowed={str(p/"ManualFeedback.java"),str(p/"FeedbackPanel.java"),"AndroidManifest.xml"}
assert set(x)==set(y) and {n for n in x if x[n]!=y[n]}==allowed
z=files(overlay);priorfiles=files(px);assert len(z)==len(priorfiles)+2 and set(priorfiles)<=set(z)
(out/"gate.json").write_text(json.dumps({"scope":"prospective_local_026_original_id_worker_still_024","schema":1,"continuous_gate":sha(cont/"gate.json"),"prior_version_gate":sha(prior/"gate.json"),"android_replaced":{n:{"old":x[n],"new":y[n]}for n in sorted(allowed)},"overlay":{n:{"old":g0["overlay"].get(n,{}).get("old"),"prior025":priorfiles.get(n),"new":z[n]}for n in sorted(z)},"worker":g0["worker"]},sort_keys=True,indent=2)+"\n")
print("PASS exact .26 original-ID version-only 2 Java + manifest, "+str(len(z))+" separate reviewed-prior local overlay files; current released .24 Worker unchanged")
