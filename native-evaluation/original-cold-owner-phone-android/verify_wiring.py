#!/usr/bin/env python3
import hashlib,json,re,sys
from pathlib import Path
import xml.etree.ElementTree as E
here=Path(__file__).resolve().parent;base=Path(sys.argv[1]);stage=Path(sys.argv[2]);p=Path("src/io/opencore/voxelpreview");bp=Path("src/io/opencore/coldownerbench")
def files(d):return {str(f.relative_to(d)):hashlib.sha256(f.read_bytes()).hexdigest() for f in d.rglob("*")if f.is_file()}
x,y=files(base),files(stage)
added={str(p/n)for n in ("ColdOwnerBenchmarkActivity.java","ColdOwnerIsolation.java","ColdOwnerBenchmarkFlow.java","ColdOwnerBenchmarkWorker.java","ColdOwnerReportCheck.java")}|{str(bp/n)for n in ("NativeColdOwner.java","AndroidColdOwner.java")}
changed={str(p/n)for n in ("LauncherActivity.java","MainActivity.java","TypedSectionViewerActivity.java","StreamingEntryGate.java","TypedPreviewHandoff.java","VoxelApplication.java","BenchmarkPlanDocuments.java")}|{"AndroidManifest.xml"}
assert set(y)-set(x)==added and not set(x)-set(y) and {k for k in x if x[k]!=y[k]}==changed
a,e0=E.parse(stage/"AndroidManifest.xml").getroot(),E.parse(base/"AndroidManifest.xml").getroot()
ns="{http://schemas.android.com/apk/res/android}"
assert a.attrib==e0.attrib and not a.findall("uses-permission") and len(a.findall("./application/activity"))==9
activities=a.findall("./application/activity");cold=[v for v in activities if v.get(ns+"name")==".ColdOwnerBenchmarkActivity"];assert len(cold)==1 and cold[0].get(ns+"exported")=="false" and cold[0].get(ns+"launchMode")=="singleTop" and not list(cold[0])
assert [v.get(ns+"name")for v in activities if v.get(ns+"exported")=="true"]==[".LauncherActivity"]
def src(n):return (stage/p/(n+".java")).read_text()
def body(s,method):
 i=s.index(method);start=s.index("{",i);d=0
 for j in range(start,len(s)):
  if s[j]=="{":d+=1
  elif s[j]=="}":
   d-=1
   if not d:return s[start:j+1]
 raise AssertionError(method)
main=src("MainActivity");typed=src("TypedSectionViewerActivity");launch=src("LauncherActivity");app=src("VoxelApplication");plans=src("BenchmarkPlanDocuments");iso=src("ColdOwnerIsolation");flow=src("ColdOwnerBenchmarkFlow");act=src("ColdOwnerBenchmarkActivity")
b=body(main,"public void onCreate(");assert b.index("admitOldOwner()")<b.index("new GameView(")<b.index("new GameRenderer(")
for n in ("protected void onResume(","protected void onPause(","protected void onDestroy(","public void onWindowFocusChanged(","protected void onActivityResult(","protected void onNewIntent("):
 assert "coldOwnerDenied" in body(main,n)
b=body(typed,"public void onCreate(");assert b.index("admitOldOwner()")<b.index("TypedPreviewHandoff.claim()")<b.index("new OrbitView(")
b=body(launch,"private void launchColdOwner(");assert b.index("coldLauncherReady()")<b.index("slotGate.authorizeOpen(token)")<b.index("ColdOwnerBenchmarkActivity.open(this)") and "slotGate.launchFailed(token)" in b
for n in ("private void openSlot(","private void proposeSlot(","private void createSlot(","private void openTypedViewer(","private void startBenchmarkPlan("):assert "StreamingPreviewLaunch.GATE.busy()" in body(launch,n)
assert "ColdOwnerBenchmarkActivity.coldBusy()" in body(launch,"private void refreshSlotList(")
for n in ("chooseInspection","chooseTypedInspection","chooseNativeMod","chooseBenchmarkPlan","readSavedWorld"):assert "ColdOwnerBenchmarkActivity.coldBusy()" in body(launch,"private void "+n+"(")
assert body(launch,"protected void onActivityResult(").count("ColdOwnerBenchmarkActivity.coldBusy()")==6
native=("inspectTypedSectionDocument","inspectNativeModDocument","exportNativeModSample","readSlotList","createTypedWorld")
docs=("readCommittedWorld","inspectWorldDocument","exportWorldDocument","requestLatest","clearLatest","preparePerformance","exportSustained","export")
for n in native:assert "ColdOwnerBenchmarkActivity.queueAppWork(" in body(app,"boolean "+n+"(")
for n in docs:
 sig=("boolean " if n=="exportSustained" else "void ")+n+"("
 if n=="export":sig="private void export("
 assert "ColdOwnerBenchmarkActivity.queueAppWork(" in body(app,sig)
assert app.count("ColdOwnerBenchmarkActivity.queueAppWork(")==len(native)+len(docs)
b=body(app,"boolean coldOwnerAppIdle(")
for k in ("slotBusy","typedBusy","modBusy","sustainedDocumentBusy","appWorkIdle"):assert k in b
assert "ColdOwnerBenchmarkActivity.queueAppWork(WORKER" in body(plans,"static boolean read(")
# Three automatic exit marker operations unchanged, and only old-game
# sparse measurement path can exist outside explicit document admission.
assert app.count("io.execute(")==3 and app.count("sustainedResourceWorker.execute(")==1
assert "jobs.isEmpty()" in body(iso,"synchronized boolean canOffer(") and "jobs.isEmpty()" in body(iso,"synchronized boolean canRun(") and "jobs.isEmpty()" in body(iso,"synchronized StreamingEntryGate.Entry claim(")
b=body(iso,"boolean enqueue(");assert b.index("beginWork()")<b.index("executor.execute(")<b.index("claimWork(w)")<b.index("job.run()")<b.index("finishWork(w)") and "cancelWork(w)" in b
assert "Boolean.FALSE.equals" in body(iso,"synchronized boolean cancelWork(") and "Boolean.TRUE.equals" in body(iso,"synchronized void finishWork(")
assert "ColdOwnerIsolation" in act and "ISOLATION.enqueue(executor,job)" in act and "idle(app)" in body(act,"protected void onCreate(")
assert "idle((VoxelApplication)" in body(act,"private void start(") and "ColdOwnerReportCheck::android" in act
b=body(flow,"private void execute(");assert b.index("compareAndSet(QUEUED,CLAIMED)")<b.index("ready()")<b.index("runner.run(")<b.index("r.state.set(DONE)")
b=body(flow,"void reconcile(");assert "s==DONE||s==CANCELLED" in b and "visit==null&&pending==null&&isolation.finish(entry)" in b
assert "session.detach(visit)" in body(act,"protected void onDestroy(") and "session.foreground(visit,next)" in body(act,"private void focus(")
assert "session.copy(visit)" in body(act,"private void copy(") and "setPrimaryClip" in body(act,"private void copy(")
for n in ("ColdOwnerBenchmarkActivity","ColdOwnerIsolation","ColdOwnerBenchmarkFlow","ColdOwnerBenchmarkWorker","ColdOwnerReportCheck"):
 s=src(n)
 for bad in ("java.net.","HttpURLConnection","FileOutputStream","nativeFrame(","nativeScene","postDelayed(","ScheduledExecutor","killProcess(","System.exit(","Runtime.getRuntime().exec("):assert bad not in s,(n,bad)
ref=here.parent/"original-cold-owner-phone-ab/results/reference.json";assert hashlib.sha256(ref.read_bytes()).hexdigest()=="0f3b7aec9c6a6c9beef1a7111dbcddc6c5d6bed9af61e067f01812d3733281ee";d=json.loads(ref.read_bytes());report=src("ColdOwnerReportCheck")
hashes=[]
for w in d["full"]:
 m=dict(w["owner_memory"]);del m["metadata_bytes"];del m["peak_metadata_bytes"]
 z=dict(w,owner_memory=m);hashes.append(hashlib.sha256(json.dumps(z,sort_keys=True,separators=(",",":"),ensure_ascii=True).encode()).hexdigest())
actual=re.search(r'SHA=\{(.*?)\};',report,re.S).group(1)
assert re.findall(r'"([0-9a-f]{64})"',actual)==hashes
print("PASS exact stage manifest/source, old entrance and shared gate, app worker/late callback fences, held run and explicit copy, exact reference hashes")
