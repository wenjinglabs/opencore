#!/usr/bin/env python3
"""0.25 source-only original-ID version prep; current released Worker untouched."""
from pathlib import Path
import sys, hashlib, shutil, json, re
here=Path(__file__).resolve().parent;ne=here.parent.parent;repo=ne.parent
if len(sys.argv)!=3:raise SystemExit("prepare.py <exact reviewed finite original-ID android> <empty outside scratch>")
base=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve()
if out.is_relative_to(repo) or out.is_relative_to(base) or base.is_relative_to(out):raise SystemExit("outside scratch only")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty outside scratch only")
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def pin(p,h):
 if p.is_symlink() or not p.is_file() or sha(p)!=h:raise SystemExit("pin mismatch "+str(p))
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit("expected exact literal "+a[:90]+" got "+str(s.count(a)))
 return s.replace(a,b)
def entries(p):return dict((f,h) for h,f in (n.split("  ",1) for n in p.read_text().splitlines()))
prefix=Path("src/io/opencore/voxelpreview")
review=ne/"release-024-class-allowlist/reviewed-sources.sha256"
pin(review,"58aedcd2ff874e17eeb883a766ab1b6d57a6e31dd1bf2249572552625ad73bb7")
finite=ne/"multi-y-finite-android/results"
pin(finite/"SHA256SUMS","3ddda0ce4773f54d15799c21476a87121dfce601e34f28d7ce3b9643a5688152")
for f,h in entries(finite/"SHA256SUMS").items():pin(finite.parent/f,h)
pin(finite/"gate.json","aae652416bb061ffe2a6550f2e66436189e196ef69b4a4f69f99fc5504cc1d51")
g=json.loads((finite/"gate.json").read_text())
expected={"src/"+f:h for f,h in entries(review).items()}
expected.update(g["added"]);expected.update(g["replaced"])
actual={str(f.relative_to(base)):f for f in (base/"src").rglob("*.java") if f.is_file()}
if len(actual)!=87 or set(actual)!=set(expected)-{"AndroidManifest.xml"}:raise SystemExit("exact87 finite Java roots required")
for f,h in expected.items():pin(base/f,h)
# Exact unmodified files for offline version validator/mirror/tests and current released Worker.
for f,h in entries(here/"base.sha256").items():pin(repo/f,h)
android=out/"android";shutil.copytree(base,android)
p=android/prefix;m=android/"AndroidManifest.xml"
m.write_text(once(once(m.read_text(),'android:versionCode="24"','android:versionCode="25"'),'android:versionName="0.24.0"','android:versionName="0.25.0"'))
def encoder(s):
 s=once(s,"// 0.24.0 is the explicitly reviewed prospective local-only candidate.","// 0.25.0 is the explicitly reviewed prospective local-only candidate.")
 s=once(s,'return "0.24.0".equals(v);','return "0.25.0".equals(v);')
 return once(s,'||"0.23.0".equals(v)||prospectiveLocalVersion(v);','||"0.23.0".equals(v)||"0.24.0".equals(v)||prospectiveLocalVersion(v);')
def panel(s):return once(s,"0.24.0 本地候选封包","0.25.0 本地候选封包")
for n,fn in (("ManualFeedback.java",encoder),("FeedbackPanel.java",panel)):
 a=p/n;a.write_text(fn(a.read_text()))
# Candidate-only overlay, all paths relative repo. Never write canonical source.
overlay=out/"overlay";old={};changed={}
def modify(path,fn):
 rel=Path("native-evaluation")/path;source=repo/rel
 old[str(rel)]=sha(source);dest=overlay/rel;dest.parent.mkdir(parents=True,exist_ok=True)
 dest.write_text(fn(source.read_text()));changed[str(rel)]=sha(dest)
def create(path,source,fn):
 rel=Path("native-evaluation")/path;dest=overlay/rel;dest.parent.mkdir(parents=True,exist_ok=True)
 if (repo/rel).exists():raise SystemExit("not a new candidate fixture "+str(rel))
 dest.write_text(fn((ne/source).read_text()));changed[str(rel)]=sha(dest)
for path,fn in (("native-preview-feedback-client/ManualFeedback.java",encoder),("voxel-opt/manual-feedback-android/src/io/opencore/voxelpreview/ManualFeedback.java",encoder),("voxel-opt/manual-feedback-android/src/io/opencore/voxelpreview/FeedbackPanel.java",panel)):
 modify(path,fn)
 if (overlay/"native-evaluation"/path).read_bytes()!=(p/Path(path).name).read_bytes():raise SystemExit("exact mirrored candidate source")
def feedbacktests(s):
 s=s.replace('"0.25.0"','"0.26.0"')
 s=s.replace('"0.24","0.24.0-beta","0.24.0\\n"','"0.25","0.25.0-beta","0.25.0\\n","0.24","0.24.0-beta","0.24.0\\n"')
 s=s.replace('"0.23.0","0.24.0"})','"0.23.0","0.24.0","0.25.0"})')
 return s.replace('equals("0.24.0"))','equals("0.25.0"))')
modify("native-preview-feedback-client/ManualFeedbackTest.java",feedbacktests)
modify("voxel-opt/manual-feedback-android/tests/FeedbackGateTest.java",feedbacktests)
# Prior exact legacy version gates, only addition .25; all old shapes exact.
for f in ("triage.py","sustained_triage.py","streaming_snapshot.py","streaming_plan_replay.py"):
 modify("voxel-opt/triage/"+f,lambda s:s.replace('"0.24.0"','"0.24.0","0.25.0"'))
def gate_version(s):
 s=s.replace("('24','0.24.0'))","('24','0.24.0'),('25','0.25.0'))")
 return once(s,"if version in (('23','0.23.0'),('24','0.24.0'),('25','0.25.0')):expected.add('.EditableScene3DManualActivity')","if version in (('23','0.23.0'),('24','0.24.0'),('25','0.25.0')):expected.add('.EditableScene3DManualActivity')\nif version==('25','0.25.0'):expected.add('.FiniteScene3DManualActivity')")
for f in ("streaming-benchmark-android","streaming-editable-ui-android"):
 modify("voxel-opt/"+f+"/tests/run-stage-tests.sh",gate_version)
# Copy+adapt exact prior candidate fixture sources; real encoder called with .25, no JSON relabel.
for kind in ("Snapshot","Replay"):
 create("voxel-opt/triage/"+kind+"025LocalFixtures.java","voxel-opt/triage/"+kind+"024LocalFixtures.java",lambda s:s.replace("024LocalFixtures","025LocalFixtures").replace("0.24","0.25"))
def triage_test(s):
 # Older positives remain and all former unknown .25 negative cases now
 # test .26. Add exact .25 schema2 positive separate from old .24.
 s=s.replace('"0.25.0"','"0.26.0"').replace('"0.23.0","0.24.0")','"0.23.0","0.24.0","0.25.0")')
 return once(s,'        self.assert_bad(dict(finite24,app_version="0.26.0"))','        self.assert_bad(dict(finite24,app_version="0.26.0"))\n        finite25=perf(version="0.25.0",storage="finite_nwp1",path="finite_baseline")\n        self.assertEqual(t.parse_perf(finite25).key[:3],("0.25.0","finite_nwp1","finite_baseline"))\n        self.assert_bad(dict(finite25,app_version="0.26.0"))\n        self.assert_bad(dict(finite25,report_schema_version=1))')
modify("voxel-opt/triage/test_triage.py",triage_test)
def sustained_test(s):
 s=s.replace('"0.25.0"','"0.26.0"')
 s=once(s,"cls.candidate24_rows=None","cls.candidate24_rows=None;cls.candidate25_rows=None")
 a=s.index("            cls.candidate24_rows=encode");b=s.index("    def test_candidate_local_021",a)
 s=s[:b]+s[a:b].replace("candidate24","candidate25").replace("0.24.0","0.25.0")+s[b:]
 a=s.index("    def test_candidate_local_024");b=s.index("    def test_actual_encoder",a)
 add=s[a:b].replace("024_actual","025_actual").replace("candidate24","candidate25").replace("0.24.0","0.25.0").replace("candidate23_rows[0]","candidate24_rows[0]")
 return s[:b]+add+s[b:]
modify("voxel-opt/triage/test_sustained_triage.py",sustained_test)
def snap_test(s):
 s=s.replace('"0.25.0"','"0.26.0"')
 s=once(s,'str(Path(__file__).with_name("Snapshot024LocalFixtures.java"))],','str(Path(__file__).with_name("Snapshot024LocalFixtures.java")),str(Path(__file__).with_name("Snapshot025LocalFixtures.java"))],')
 a=s.index("            cls.candidate24=");b=s.index("    def test_exact_actual_java",a)
 s=s[:b]+s[a:b].replace("candidate24","candidate25").replace("Snapshot024","Snapshot025")+s[b:]
 return once(s,'        self.assertNotEqual(key23,key24)','        self.assertNotEqual(key23,key24)\n        key25,_,_=s.parse(self.candidate25);self.assertEqual(key25,("0.25.0",30,"all_rebuilt"))\n        self.assertNotEqual(key24,key25)\n        with self.assertRaises(Invalid):s.parse(dict(self.candidate25,app_version="0.26.0"))\n        with self.assertRaises(Invalid):s.parse(dict(self.candidate25,kind="owned_egl_operation_window"))')
modify("voxel-opt/triage/test_streaming_snapshot.py",snap_test)
def replay_test(s):
 s=s.replace('"0.25.0"','"0.26.0"')
 # Require complete actual files if optional prebuilt fixture path supplied.
 s=s.replace('(Path(external)/"replay024-local-valid.json").is_file():','(Path(external)/"replay024-local-valid.json").is_file() and (Path(external)/"replay025-local-valid.json").is_file():')
 # Exact prior compiler list and actual per-mode runs repeated at new version.
 m=re.search(r'([ \t]*str\([^\n]*?Replay024LocalFixtures\.java"\)\))',s)
 if not m:raise SystemExit("replay compile list")
 s=s.replace(m.group(1),m.group(1)+", "+m.group(1).strip().replace("Replay024","Replay025"),1)
 a=s.index("            run24=subprocess.run");b=s.index("    def test_exact_018",a)
 s=s[:b]+s[a:b].replace("run24","run25").replace("Replay024","Replay025").replace("replay024","replay025")+s[b:]
 a=s.index("    def test_exact_024");b=s.index("    def ",a+8)
 block=s[a:b].replace("exact_024","exact_025").replace("replay024","replay025").replace("r24","r25").replace("x24","x25").replace("0.24.0","0.25.0").replace("replay023","replay024").replace("x23","x24")
 return s[:b]+block+s[b:]
modify("voxel-opt/triage/test_streaming_plan_replay.py",replay_test)
# Exact Android delta (two Java files and manifest version-only); no app-ID transformation.
def files(d):return {str(f.relative_to(d)):sha(f) for f in d.rglob("*") if f.is_file()}
x,y=files(base),files(android);allowed={str(prefix/"ManualFeedback.java"),str(prefix/"FeedbackPanel.java"),"AndroidManifest.xml"}
assert set(x)==set(y) and {k for k in x if x[k]!=y[k]}==allowed
assert "0.25.0" in m.read_text() and 'package="io.opencore.voxelpreview"' in m.read_text()
(out/"gate.json").write_text(json.dumps({"schema":1,"scope":"prospective_local_025_original_id","android_replaced":{k:{"old":x[k],"new":y[k]} for k in sorted(allowed)},"overlay":{k:{"old":old.get(k),"new":changed[k]} for k in sorted(changed)},"worker":{f:h for f,h in entries(here/"base.sha256").items() if f.startswith("native-evaluation/native-preview-telemetry/")},"finite_gate":sha(finite/"gate.json")},indent=2,sort_keys=True)+"\n")
print("PASS exact .25 prospective original-ID: two Java replacements + manifest version, "+str(len(changed))+" separate candidate-only offline overlay files; unchanged Worker pins")
