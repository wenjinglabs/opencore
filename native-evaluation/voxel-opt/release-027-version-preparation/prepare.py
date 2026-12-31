#!/usr/bin/env python3
"""Exact version-only prospective original-ID 0.27 from reviewed optional .26 metrics."""
from pathlib import Path
import hashlib,json,sys,shutil
r=Path(__file__).resolve().parent;ne=r.parent.parent;repo=ne.parent
if len(sys.argv)!=4:raise SystemExit("prepare.py <exact .26 optional metrics Android> <exact prior .26 version stage> <empty outside scratch>")
base,prev,out=map(lambda p:Path(p).resolve(),sys.argv[1:])
if any(out.is_relative_to(p) or p.is_relative_to(out) for p in (repo,base,prev)):raise SystemExit("separate outside scratch only")
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def pin(p,h):
 if not p.is_file() or p.is_symlink() or sha(p)!=h:raise SystemExit("pin mismatch "+str(p))
def entries(p):return {n:h for h,n in (line.split("  ",1) for line in p.read_text().splitlines())}
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit("expected unique "+a[:100]+" got "+str(s.count(a)))
 return s.replace(a,b)
def verify_manifest(folder,h,gate):
 pin(folder/"results/SHA256SUMS",h)
 for n,x in entries(folder/"results/SHA256SUMS").items():pin(folder/n,x)
 pin(folder/"results/gate.json",gate)
 return json.loads((folder/"results/gate.json").read_text())
review=ne/"release-025-class-allowlist"
pin(review/"SHA256SUMS","0aa7c9354c6787d5ff65a822d9ea7adc986d5d04ab75a6fffbc09480ab801fdc")
pin(review/"reviewed-sources.sha256","2d09a9f81e8bee731d1be4f7478875ff62a5471d1ae2315853dbe4ca2c716308")
cont=ne/"multi-y-finite-interactive-android";g=verify_manifest(cont,"ae3c6edb36c889e60704bd06b208c6f978d9491da7fcd8736ea1dad4ef1d96c0","95060e65d1e6b36bb55754d2067c1a44847f79a62feeda80c5ebf7273be200fd")
prior=r.parent/"release-026-version-preparation";v=verify_manifest(prior,"caf240064638ab31b84030f36c15060a7efd799d020a6a2f25f7723cba7704a2","4dd125fb0db44b4106b6d8b382d8a6f74447b3de3c9e08b55fcbf454ad4719af")
metrics=ne/"multi-y-finite-continuous-diagnostics-android";d=verify_manifest(metrics,"8f7cff1f9fdc73f9d96401e7eedd8cca113df1aa3773609db0f432dc5d68fd7e","7d99a9c89b53e733cb9f9f409ef9c53d277dc4623211158c08eabbe1288219e0")
expected={"src/"+n:h for n,h in entries(review/"reviewed-sources.sha256").items()}
expected.update(g["added"]);expected.update({n:x["new"] for n,x in g["changed"].items()})
expected.update({n:x["new"] for n,x in v["android_replaced"].items()})
expected.update(d["added"]);expected.update({n:x["new"] for n,x in d["changed"].items()})
actual={str(f.relative_to(base)):f for f in (base/"src").rglob("*.java") if f.is_file()};actual["AndroidManifest.xml"]=base/"AndroidManifest.xml"
if len(expected)!=90 or set(actual)!=set(expected):raise SystemExit("exact 89 Java + relative .26 manifest required")
for n,h in expected.items():pin(actual[n],h)
pin(prev/"gate.json",sha(prior/"results/gate.json"));px=prev/"overlay"
if {str(f.relative_to(px))for f in px.rglob("*")if f.is_file()}!=set(v["overlay"]):raise SystemExit("exact prior 23-file overlay only")
for n,x in v["overlay"].items():
 pin(px/n,x["new"])
 if x["old"] is None:
  if (repo/n).exists():raise SystemExit("unexpected tracked candidate fixture "+n)
 else:pin(repo/n,x["old"])
for n,h in v["worker"].items():pin(repo/n,h)
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty outside scratch only")
a=out/"android";shutil.copytree(base,a);p=Path("src/io/opencore/voxelpreview")
m=a/"AndroidManifest.xml";m.write_text(once(once(m.read_text(),'android:versionCode="26"','android:versionCode="27"'),'android:versionName="0.26.0"','android:versionName="0.27.0"'))
def encoder(s):
 return once(once(once(s,"// 0.26.0 is the explicitly reviewed prospective local-only candidate.","// 0.27.0 is the explicitly reviewed prospective local-only candidate."),'return "0.26.0".equals(v);','return "0.27.0".equals(v);'),'||"0.25.0".equals(v)||prospectiveLocalVersion(v);','||"0.25.0".equals(v)||"0.26.0".equals(v)||prospectiveLocalVersion(v);')
def panel(s):return once(s,"0.26.0 本地候选封包","0.27.0 本地候选封包")
def measured(s):return once(s,'static final String VERSION="0.26.0";','static final String VERSION="0.27.0";')
for n,fn in (("ManualFeedback.java",encoder),("FeedbackPanel.java",panel),("FiniteContinuousMetrics.java",measured)):
 q=a/p/n;q.write_text(fn(q.read_text()))
overlay=out/"overlay";shutil.copytree(px,overlay)
def mod(path,fn):
 n=Path("native-evaluation")/path;q=overlay/n
 if str(n) not in v["overlay"]:raise SystemExit("not prior pinned overlay "+str(n))
 q.write_text(fn(q.read_text()))
def add(path,priorpath,fn):
 n=Path("native-evaluation")/path;b=Path("native-evaluation")/priorpath
 if (repo/n).exists() or (overlay/n).exists():raise SystemExit("new fixture exists")
 (overlay/n).write_text(fn((px/b).read_text()))
for path,fn in (("native-preview-feedback-client/ManualFeedback.java",encoder),("voxel-opt/manual-feedback-android/src/io/opencore/voxelpreview/ManualFeedback.java",encoder),("voxel-opt/manual-feedback-android/src/io/opencore/voxelpreview/FeedbackPanel.java",panel)):
 mod(path,fn);assert (overlay/"native-evaluation"/path).read_bytes()==(a/p/Path(path).name).read_bytes()
def feedback_test(s):
 s=s.replace('"0.27.0"','"0.28.0"').replace('"0.26","0.26.0-beta","0.26.0\\n"','"0.27","0.27.0-beta","0.27.0\\n","0.26","0.26.0-beta","0.26.0\\n"')
 return s.replace('"0.25.0","0.26.0"})','"0.25.0","0.26.0","0.27.0"})').replace('equals("0.26.0"))','equals("0.27.0"))').replace('v.equals("0.26.0")','v.equals("0.27.0")').replace('version.equals("0.26.0")','version.equals("0.27.0")')
for f in ("native-preview-feedback-client/ManualFeedbackTest.java","voxel-opt/manual-feedback-android/tests/FeedbackGateTest.java"):mod(f,feedback_test)
def version_gate(s):return s.replace("('26','0.26.0'))","('26','0.26.0'),('27','0.27.0'))")
def feedback_script(s,ui=False):
 s=s.replace("r.app_version='0.27.0'","r.app_version='0.28.0'").replace("r.app_version='0.26.0'","r.app_version='0.27.0'").replace("r.app_version='0.26.0-beta'","r.app_version='0.27.0-beta'").replace("r.app_version='0.26.0\\n'","r.app_version='0.27.0\\n'").replace("future0.27","future0.28")
 if ui:
  s=once(s,"exact26Marker=0,denied25=0,denied26=0","exact26Marker=0,exact27=0,exact27Marker=0,denied25=0,denied26=0,denied27=0")
  s=once(s,"  if(event.app_version==='0.25.0'){\n","  if(event.app_version==='0.27.0'){exact27++;if(event.kind==='crash')exact27Marker++;}\n  if(event.app_version==='0.25.0'){\n")
  s=once(s,"    if(!denied(event))throw Error('candidate local 0.26 admitted');denied26++;\n  }else{","    if(!denied(event))throw Error('candidate local 0.26 admitted');denied26++;\n  }else if(event.app_version==='0.27.0'){\n    if(!denied(event))throw Error('candidate local 0.27 admitted');denied27++;\n  }else{")
  s=once(s,"bad!==777","bad!==840")
  s=once(s,"denied25!==9||denied26!==9","denied25!==9||denied26!==9||exact27!==9||exact27Marker!==1||denied27!==9")
  s=s.replace("9 exact candidate 0.26 incl1 marker ('+denied26+' denied)","9 exact local 0.26 incl1 marker ('+denied26+' denied), 9 exact candidate 0.27 incl1 marker ('+denied27+' denied)")
  s=version_gate(s);s=once(s,"'0.25.0','0.26.0'])","'0.25.0','0.26.0','0.27.0'])")
  s=s.replace("0.26.0 本地候选封包","0.27.0 本地候选封包").replace("'\"0.27.0\".equals(v)' not in encoder","'\"0.28.0\".equals(v)' not in encoder")
 else:
  s=once(s,"exact26=0,rejected=0,denied25=0,denied26=0","exact26=0,exact27=0,rejected=0,denied25=0,denied26=0,denied27=0")
  s=once(s," if(original.app_version==='0.25.0'){"," if(original.app_version==='0.27.0')exact27++;\n if(original.app_version==='0.25.0'){")
  s=once(s,"   if(!denied(original))throw Error('candidate local 0.26 admitted');denied26++;\n }else{","   if(!denied(original))throw Error('candidate local 0.26 admitted');denied26++;\n }else if(original.app_version==='0.27.0'){\n   if(!denied(original))throw Error('candidate local 0.27 admitted');denied27++;\n }else{")
  s=once(s,"rejected!==980","rejected!==1078")
  s=once(s,"exact26!==14||denied25!==14||denied26!==14","exact26!==14||exact27!==14||denied25!==14||denied26!==14||denied27!==14")
  s=s.replace("'+exact26+' exact candidate 0.26 ('+denied26+' denied)","'+exact26+' exact local 0.26 ('+denied26+' denied), '+exact27+' exact candidate 0.27 ('+denied27+' denied)")
 return s
mod("native-preview-feedback-client/run.sh",feedback_script)
mod("voxel-opt/manual-feedback-android/tests/run-stage-tests.sh",lambda s:feedback_script(s,True))
for f in ("streaming-benchmark-android","streaming-editable-ui-android"):mod("voxel-opt/"+f+"/tests/run-stage-tests.sh",version_gate)
for f in ("triage.py","sustained_triage.py","streaming_snapshot.py","streaming_plan_replay.py"):mod("voxel-opt/triage/"+f,lambda s:s.replace('"0.26.0"','"0.26.0","0.27.0"'))
for k in ("Snapshot","Replay"):
 add("voxel-opt/triage/"+k+"027LocalFixtures.java","voxel-opt/triage/"+k+"026LocalFixtures.java",lambda s:s.replace("026LocalFixtures","027LocalFixtures").replace("0.26","0.27"))
def rolling(s):
 s=s.replace('"0.27.0"','"0.28.0"').replace('"0.25.0","0.26.0")','"0.25.0","0.26.0","0.27.0")')
 a=s.index('        finite26=perf(');b=s.index('        self.assert_bad(dict(finite26,report_schema_version=1))',a)+len('        self.assert_bad(dict(finite26,report_schema_version=1))')
 return s[:b]+"\n"+s[a:b].replace("finite26","finite27").replace("0.26.0","0.27.0")+s[b:]
mod("voxel-opt/triage/test_triage.py",rolling)
def sustained(s):
 s=s.replace('"0.27.0"','"0.28.0"');s=once(s,"cls.candidate26_rows=None","cls.candidate26_rows=None;cls.candidate27_rows=None")
 a=s.index("            cls.candidate26_rows=encode");b=s.index("    def test_candidate_local_021",a)
 s=s[:b]+s[a:b].replace("candidate26","candidate27").replace("0.26.0","0.27.0")+s[b:]
 a=s.index("    def test_candidate_local_026");b=s.index("    def test_actual_encoder",a)
 return s[:b]+s[a:b].replace("026_actual","027_actual").replace("candidate26","candidate27").replace("0.26.0","0.27.0").replace("candidate25_rows[0]","candidate26_rows[0]")+s[b:]
mod("voxel-opt/triage/test_sustained_triage.py",sustained)
def snap(s):
 s=s.replace('"0.27.0"','"0.28.0"')
 s=once(s,'str(Path(__file__).with_name("Snapshot026LocalFixtures.java"))],','str(Path(__file__).with_name("Snapshot026LocalFixtures.java")),str(Path(__file__).with_name("Snapshot027LocalFixtures.java"))],')
 a=s.index("            cls.candidate26=");b=s.index("    def test_exact_actual_java",a)
 s=s[:b]+s[a:b].replace("candidate26","candidate27").replace("Snapshot026","Snapshot027")+s[b:]
 return once(s,'        self.assertNotEqual(key25,key26)','        self.assertNotEqual(key25,key26)\n        key27,_,_=s.parse(self.candidate27);self.assertEqual(key27,("0.27.0",30,"all_rebuilt"))\n        self.assertNotEqual(key26,key27)\n        with self.assertRaises(Invalid):s.parse(dict(self.candidate27,app_version="0.28.0"))\n        with self.assertRaises(Invalid):s.parse(dict(self.candidate27,kind="finite_continuous_local"))')
mod("voxel-opt/triage/test_streaming_snapshot.py",snap)
def replay(s):
 s=s.replace('"0.27.0"','"0.28.0"')
 s=once(s,'(Path(external)/"replay026-local-valid.json").is_file():','(Path(external)/"replay026-local-valid.json").is_file() and (Path(external)/"replay027-local-valid.json").is_file():')
 s=once(s,'str(Path(__file__).with_name("Replay026LocalFixtures.java"))],','str(Path(__file__).with_name("Replay026LocalFixtures.java")),str(Path(__file__).with_name("Replay027LocalFixtures.java"))],')
 a=s.index("            run26=subprocess.run");b=s.index("    def test_exact_018",a)
 s=s[:b]+s[a:b].replace("run26","run27").replace("Replay026","Replay027").replace("replay026","replay027")+s[b:]
 a=s.index("    def test_exact_026");b=s.index("    def ",a+8)
 return s[:b]+s[a:b].replace("exact_026","exact_027").replace("replay026","replay027").replace("r26","r27").replace("x26","x27").replace("0.26.0","0.27.0").replace("replay025","replay026").replace("x25","x26")+s[b:]
mod("voxel-opt/triage/test_streaming_plan_replay.py",replay)
def worker_test(s):
 s=once(s,"let candidate25=0,candidate26=0;","let candidate25=0,candidate26=0,candidate27=0;")
 a=s.index("  if(e.app_version==='0.26.0'){");b=s.index("  validate(e);",a)
 s=s[:b]+s[a:b].replace("0.26.0","0.27.0").replace("candidate26","candidate27")+s[b:]
 s=once(s,"assert.equal(candidate26,14);assert.equal(rows(db),112)","assert.equal(candidate26,14);assert.equal(candidate27,14);assert.equal(rows(db),112)")
 s=once(s,"actual candidates .25/.26 and owned EGL refused","actual candidates .25/.26/.27 and owned EGL refused")
 return s.replace("14 actual .25 +14 actual .26 denied","14 actual .25 +14 actual .26 +14 actual .27 denied")
mod("native-preview-telemetry/test/worker.test.mjs",worker_test)
mod("voxel-opt/streaming-benchmark-corpus/validate-corpus-reports.py",lambda s:s.replace("'0.27.0'","'0.28.0'").replace("0.27 refused","0.28 refused"))
mt=out/"metrics-tests";shutil.copytree(metrics/"tests",mt)
for n in ("FiniteContinuousMetricsTest.java","FiniteContinuousMetricsTickerTest.java","FiniteContinuousMetricsHostTest.java","validate_reports.py","worker_denial.mjs"):
 q=mt/n;s=q.read_text().replace('0.27.0','0.28.0').replace('0.26.0','0.27.0')
 if n.endswith(".java") and n!="FiniteContinuousMetricsHostTest.java":
  s=s.replace('!supported("0.25.0")','!supported("0.25.0")&&!supported("0.26.0")').replace('!f.ticker.startMeasured("0.25.0")','!f.ticker.startMeasured("0.25.0")&&!f.ticker.startMeasured("0.26.0")')
 if n=="validate_reports.py":s=s.replace('("app_version","0.28.0")','("app_version","0.28.0"),("app_version","0.26.0")')
 if n=="worker_denial.mjs":s=s.replace("['0.27.0','0.24.0']","['0.27.0','0.26.0','0.25.0','0.24.0']")
 q.write_text(s)
q=mt/"verify_wiring.py";q.write_text(once(q.read_text(),'ok((a/"AndroidManifest.xml").read_bytes()==(base/"AndroidManifest.xml").read_bytes())','ok((a/"AndroidManifest.xml").read_text()==(base/"AndroidManifest.xml").read_text().replace(\'versionCode="26"\',\'versionCode="27"\',1).replace(\'versionName="0.26.0"\',\'versionName="0.27.0"\',1))'))
def files(d):return {str(f.relative_to(d)):sha(f) for f in d.rglob("*")if f.is_file()}
x,y=files(base),files(a);allowed={str(p/name)for name in ("ManualFeedback.java","FeedbackPanel.java","FiniteContinuousMetrics.java")}|{"AndroidManifest.xml"}
assert set(x)==set(y) and {n for n in x if x[n]!=y[n]}==allowed
z=files(overlay);priorfiles=files(px);assert len(z)==len(priorfiles)+2 and set(priorfiles)<=set(z)
(out/"gate.json").write_text(json.dumps({"scope":"prospective_local_027_original_id_worker_still_024","schema":1,"metrics_gate":sha(metrics/"results/gate.json"),"prior_version_gate":sha(prior/"results/gate.json"),"android_replaced":{n:{"old":x[n],"new":y[n]}for n in sorted(allowed)},"overlay":{n:{"old":v["overlay"].get(n,{}).get("old"),"prior026":priorfiles.get(n),"new":z[n]}for n in sorted(z)},"metrics_tests":files(mt),"worker":v["worker"]},sort_keys=True,indent=2)+"\n")
print("PASS exact .27 version-only 3 Java + manifest; "+str(len(z))+" separate overlay files and six versioned metrics tests; released .24 Worker unchanged")
