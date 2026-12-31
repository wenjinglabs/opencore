#!/usr/bin/env python3
"""Source-only composition audit; does not execute Android or native code."""
from pathlib import Path
import re, hashlib, json, sys, xml.etree.ElementTree as ET
base,stage=map(Path,sys.argv[1:3]);p=Path("src/io/opencore/voxelpreview")
def hashes(d):return {str(f.relative_to(d)):hashlib.sha256(f.read_bytes()).hexdigest() for f in d.rglob("*") if f.is_file()}
checks=0
def yes(v,why):
 global checks
 checks+=1
 if not v:raise AssertionError(why)
a,b=hashes(base),hashes(stage);gate=json.loads((stage.parent/"gate.json").read_text())
roots=set("ActionProof CpuPort EntryHandoff Execution Form Info JniCalls ManualActivity ManualIntent ManualSession OwnerPort Preview Route".split())
adds={str(p/("FiniteScene3D"+n+".java")) for n in roots};changes={str(p/"LauncherActivity.java"),str(p/"StreamingEntryGate.java"),"AndroidManifest.xml"}
yes(set(b)-set(a)==adds and not set(a)-set(b),"exact thirteen adds")
yes({k for k in a if a[k]!=b[k]}==changes,"exact only reviewed replacements")
yes(gate["added"]=={k:b[k] for k in adds} and gate["replaced"]=={k:b[k] for k in changes},"exact gate digest")
yes(len(list((stage/"src").rglob("*.java")))==87,"SDK source count")
# All predecessor components/attributes byte-identical except appended one.
ns="{http://schemas.android.com/apk/res/android}";M=ET.parse(stage/"AndroidManifest.xml").getroot();old=ET.parse(base/"AndroidManifest.xml").getroot()
app=M.find("application");prev=old.find("application")
yes(M.attrib==old.attrib and M.attrib[ns+"versionCode"]=="24","source-only version")
yes(not M.findall("uses-permission") and not M.findall("uses-permission-sdk-23"),"no network/new permissions")
yes(app.attrib==prev.attrib and app.attrib[ns+"allowBackup"]=="false","prior application unchanged")
def canon(n):return (n.tag,n.attrib,(n.text or "").strip(),tuple(canon(c) for c in n))
yes(len(app)==len(prev)+1 and [canon(n) for n in list(app)[:-1]]==[canon(n) for n in prev],"all old activity exact")
new=list(app)[-1]
yes(new.tag=="activity" and new.attrib=={ns+"name":".FiniteScene3DManualActivity",ns+"exported":"false",ns+"launchMode":"singleTop",ns+"configChanges":"orientation|screenSize|keyboardHidden"} and not list(new),"original-ID nonexported Activity (side-by-side recipe separately qualifies names)")
yes([n.attrib[ns+"name"] for n in app.findall("activity") if n.attrib[ns+"exported"]=="true"]==[".LauncherActivity"],"one exported entry")
def read(n,d=stage):return (d/p/(n+".java")).read_text()
U=read("FiniteScene3DManualActivity");L=read("LauncherActivity");P=read("FiniteScene3DPreview")
yes(P.count('System.loadLibrary("voxelpreview")')==1 and len(re.findall(r"\bstatic native\b",P))==26,"one DSO unchanged JNI ABI")
yes(not re.search(r"\bstatic native\b|System\.loadLibrary|GLSurfaceView|\.eglSwapBuffers\(",U),"Activity reuses strict route and holder")
yes("new FiniteScene3DJniCalls(app)" in U and "getApplicationContext()" in U and "getFilesDir()" not in U and "getIntent()" not in U,"trusted context only")
yes("ENTRY.claim()" in U and "ENTRY.current(exact,process)" in U and "ENTRY.abandonUnbound(exact)" in U,"exact entry no second binding")
yes("ENTRY.detach(entry,scene)" in U and "ENTRY.releaseParked(parked,process)" in U and "process.cleanNoLease()" in U,"exact gate cleanup")
yes("process.loop.shutdownClean(1000)" in U and "processCpu.isTerminated()" in U,"no owner/worker replacement on uncertainty")
yes("scene.foreground(visit,false);" in U and "finally{try{bridge.pauseAndRevoke();}" in U and "try{if(bridge!=null)bridge.detachCallbacks();}" in U,"mandatory holder drain nested finally")
destroy=U.split("@Override protected void onDestroy(){",1)[1].split("private void enabled",1)[0]
yes(destroy.index("bridge.detachCallbacks()")<destroy.index("ENTRY.detach(entry,scene)")<destroy.index("ui.removeCallbacks(poll)"),"mandatory drain before scheduler cancellation")
yes("private void cancelIntent(){intent=null;frameScope=null;}" in U,"no allocation on scope cancellation")
yes("scene.modal(visit)" in U and "visibleModal!=scene.modal(visit)" in U and "scene.confirm(visit,exact,decision)" in U,"exact distinct inline consent")
yes("b.slate()>=2&&scene.canEdit(visit)" in U and "(action==1||action==2&&b.amber()>0)&&scene.canEdit(visit)" in U,"exact current stock and action receipt")
yes(U.count("Action.craft()")==1 and U.count("Action.edit(action)")==1 and "Action.craft(),false,false" in U and "Action.edit(action),false,false" in U and "Action.select(" not in U,"only one deliberate named craft/action; no palette")
yes("native_demo:make_amber_tile" in U and "移除无掉落、无返还" in U and "b.live(),b.saved(),b.deltaRevision(),b.savedDelta()" in U,"truthful finite and independent revisions")
yes("scene.open(visit,exact)" in U and U.count("scene.open(visit,exact)")==1 and "FiniteScene3DForm.open(createNew" in U,"explicit create or open only")
yes("Kind k=next==FiniteScene3DManualIntent.Next.DRAW?Kind.DRAW:next==FiniteScene3DManualIntent.Next.PRESENT?Kind.PRESENT:Kind.STAGE;" in U,"bounded continuation cannot craft/commit/save")
yes("refresh(false)" in U and "if(allowExplicitIntent)advanceIntent();" in U,"metadata poll never issues draw/edit")
yes("if(!live||profile<0||!scene.canOpen(visit))return;" in U,"explicit user form/profile")
yes("Kind.SAVE),false,false" in U and "Kind.RECONCILE),false,false" in U and "Kind.PREPARE_RECOVERY),false,false" in U,"manual disk/consent requests")
yes("if(!liveLauncher()||!hasWindowFocus())return;" in L and "resume!=retained" in L and "StreamingPreviewLaunch.GATE.busy()" in L,"explicit current launcher recheck")
yes("WorldSlotGate.Token token=slotGate.beginOpenPreview();" in L and "token==null||!slotGate.authorizeOpen(token)" in L and "resume?FiniteScene3DManualActivity.resume(this):FiniteScene3DManualActivity.open(this)" in L and "slotGate.launchFailed(token)" in L,"explicit one shared launcher reservation")
yes("FiniteScene3DManualActivity.cancelUnclaimed()" in L and "refreshFinite3D()" in L,"offer cancellation and refresh")
G=read("StreamingEntryGate");G0=read("StreamingEntryGate",base)
yes(G.replace(",FINITE3D", "", 1)==G0,"shared gate only new exclusive mode")
for n in ["ActionProof","CpuPort","EntryHandoff","Execution","Form","Info","JniCalls","ManualActivity","ManualIntent","ManualSession","OwnerPort","Preview","Route"]:
 s=read("FiniteScene3D"+n)
 yes(not re.search(r"import\s+(?:java\.net\.|android\.net\.|javax\.net\.)|\bHttpsURLConnection\b|\bHttpURLConnection\b",s),"no network code "+n)
print("PASS",checks,"full exact finite-source/manifest/wiring assertions (source only)")
