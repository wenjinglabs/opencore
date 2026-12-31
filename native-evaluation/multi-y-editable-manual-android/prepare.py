#!/usr/bin/env python3
"""Narrow editable Activity source candidate. Exact existing Android source
copy, no manifest/Launcher/version/sign/package edit. Scratch only.
"""
import hashlib,json,shutil,subprocess,sys,xml.etree.ElementTree as E
from pathlib import Path
here=Path(__file__).resolve().parent
ev=here.parent
base=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve()
if out.is_relative_to(ev.parent) or out==base or out.is_relative_to(base):raise SystemExit("explicit external scratch output")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch required")
src=base/"src/io/opencore/voxelpreview";manifest=base/"AndroidManifest.xml"
session=ev/"multi-y-editable-manual-session";glue=ev/"multi-y-editable-owner-route-glue"
native=ev/"multi-y-editable-jni/tests/io/opencore/voxelpreview/EditableScene3DPreview.java"
def check(p,digest):
 if hashlib.sha256(p.read_bytes()).hexdigest()!=digest:raise SystemExit("source pin mismatch "+p.name)
pins={
 session/"prepare.py":"9e56db810428c199f0f25af9cd82b07cbc6534a85e2af798e9e62fd95329580d",
 session/"EditableScene3DManualSession.java":"a3065abbfad94aa80f1694ed6b94a48ceea4d5e5b9f2a5b5ba2d9c1ffad2058e",
 session/"EditableScene3DEntryHandoff.java":"fafdd7c62d2009489b1fbe1fd49debe708cfc9cb3c78f20d0095dd583caef14c",
 src/"EglOwnerLoop.java":"ac26d42b3a5f62dafb145ff13cf123a49f47c03587e033507a87c2f2ba4f818b",
 src/"StreamingEntryGate.java":"1cebc3f56c22f6b104ffca6f10a24c02fcc7f4b889c54d181aeb6901b07c8a12",
 src/"SurfaceHolderEglBridge.java":"347eeb8e5f1c268e1a917b40978300b6552cd7ab31014c9f2b83e8c3e1d99102",
 src/"AndroidEgl14Backend.java":"cbb9cea7e0fd3b91d847d842bcfc5c5640008382a44f6e87f45643d674fc0a79",
 src/"AndroidDisplayRef.java":"2df7f92480d53beb4ddcfd3683246543f7a2f7b5bafeb4982c26b77a19ea46b4",
 src/"StreamingPreviewLaunch.java":"0b206b63fdabb55b559bf46ee751a47054bfdb091bd87467cf16c2881e9969ec",
 native:"23c96ef3ffafb649693e298c9eadde2a6a20c7076e8cb31a28849ef60cf924ca",
}
for p,h in pins.items():check(p,h)
m=E.parse(manifest).getroot();ns="{http://schemas.android.com/apk/res/android}"
activities=m.findall("application/activity")
expected={".LauncherActivity",".MainActivity",".TypedSectionViewerActivity",".StreamingPreviewActivity",".StreamingBenchmarkActivity",".EditableStreamingActivity",".OriginalScene3DManualActivity"}
assert m.get("package")=="io.opencore.voxelpreview" and (m.get(ns+"versionCode"),m.get(ns+"versionName"))==("22","0.22.0")
assert not m.findall("uses-permission") and len(activities)==len(expected) and {a.get(ns+"name") for a in activities}==expected
assert [x.get(ns+"name") for x in activities if x.get(ns+"exported")=="true"]==[".LauncherActivity"]
assert all(x.get(ns+"exported")=="false" and not x.findall("intent-filter") for x in activities if x.get(ns+"name")!=".LauncherActivity")
gen=out/"generated";gen.mkdir();subprocess.run([sys.executable,str(session/"prepare.py"),str(gen)],check=True)
target=out/"android";target.mkdir()
shutil.copytree(base/"src",target/"src")
shutil.copyfile(manifest,target/"AndroidManifest.xml")
dest=target/"src/io/opencore/voxelpreview"
changed=["EglOwnerLoop.java","StreamingEntryGate.java"]
added=[]
for name in changed:shutil.copyfile(gen/name,dest/name)
def add(p,name=None):
 name=name or p.name
 if (dest/name).exists():raise SystemExit("new source exists "+name)
 shutil.copyfile(p,dest/name);added.append(name)
for name in ["EditableScene3DInfo.java","EditableScene3DRoute.java"]:add(gen/name)
for name in ["EditableScene3DExecution.java","EditableScene3DJniCalls.java","EditableScene3DCpuPort.java","EditableScene3DOwnerPort.java"]:add(glue/name)
for name in ["EditableScene3DManualSession.java","EditableScene3DEntryHandoff.java"]:add(session/name)
decl=native.read_bytes();assert decl.count(b'System.loadLibrary("editable3d")')==1
name="EditableScene3DPreview.java";assert not (dest/name).exists()
(dest/name).write_bytes(decl.replace(b'System.loadLibrary("editable3d")',b'System.loadLibrary("voxelpreview")',1));added.append(name)
for p in sorted((here/"src/io/opencore/voxelpreview").glob("*.java")):add(p)
assert len(added)==12
before={p.relative_to(base/"src"):p for p in (base/"src").rglob("*.java")}
after={p.relative_to(target/"src"):p for p in (target/"src").rglob("*.java")}
assert not (before.keys()-after.keys())
assert {p.name for p in after.keys()-before.keys()}==set(added)
assert {p.name for p in before.keys()&after.keys() if before[p].read_bytes()!=after[p].read_bytes()}==set(changed)
assert (target/"AndroidManifest.xml").read_bytes()==manifest.read_bytes() and (dest/"LauncherActivity.java").read_bytes()==(src/"LauncherActivity.java").read_bytes()
proof={"added":sorted(added),"replaced":sorted(changed),"unchanged_manifest":True,"unchanged_launcher":True,
       "sha256":{n:hashlib.sha256((dest/n).read_bytes()).hexdigest() for n in sorted(added+changed)}}
(out/"source-gate.json").write_text(json.dumps(proof,indent=2)+"\n")
print("PASS isolated exact Android source delta 12 added + 2 replaced, prior sources/manifest/Launcher unchanged")
