#!/usr/bin/env python3
"""Exact frozen JNI/UI bridge source gate for isolated or eventual APK source tree."""
import argparse, hashlib, pathlib, re, subprocess, sys, tempfile, xml.etree.ElementTree as ET
ROOT=pathlib.Path(__file__).resolve().parent.parent
APP="io/opencore/voxelpreview"
A="{http://schemas.android.com/apk/res/android}"
OLD={".LauncherActivity",".MainActivity",".TypedSectionViewerActivity",".StreamingPreviewActivity",
     ".StreamingBenchmarkActivity",".EditableStreamingActivity"}
NEW=".OriginalScene3DManualActivity"
MANUAL=("OriginalScene3DManualActivity.java","Scene3DEntryHandoff.java","Scene3DManualSession.java")
INTERACTIVE=("Scene3DInteractive.java","Scene3DInteractiveTicker.java","Scene3DTouchInput.java")
GATE_AFTER="1cebc3f56c22f6b104ffca6f10a24c02fcc7f4b889c54d181aeb6901b07c8a12"
COPY_OWNER=("EglOwnerLoop.java","AndroidDisplayRef.java","AndroidEgl14Backend.java","SurfaceHolderEglBridge.java")
COPY_ROUTE=("Scene3DInfo.java","Scene3DRoute.java","Scene3DPresentInfo.java","Scene3DPresentJniAdapter.java")
def need(ok,message):
    if not ok:raise ValueError(message)
def exact(a,b):
    need(a.is_file() and b.is_file() and a.read_bytes()==b.read_bytes(),"source copy differs: "+a.name)
def gate(stage,phase):
    src=stage/"android/src"/APP
    with tempfile.TemporaryDirectory(prefix="scene3d-source-gate-") as tmp:
        gen=pathlib.Path(tmp)/"route"
        subprocess.run([sys.executable,"-B",str(ROOT/"original-scene-present-ui-3d/prepare.py"),str(gen)],
                       check=True,timeout=20,stdout=subprocess.DEVNULL)
        for name in COPY_ROUTE:exact(src/name,gen/name)
        bind=pathlib.Path(tmp)/"bind"
        subprocess.run([sys.executable,"-B",str(ROOT/"original-scene-present-jni-3d/tests/extend-tests.py"),
                        str(bind),"voxelpreview"],check=True,timeout=20,stdout=subprocess.DEVNULL)
        expected=(bind/"OriginalScene3DPreview.java").read_text().replace(
          "Host exact JNI signature fixture only; no Android Activity.",
          "Internal exact JNI signatures; no Activity and no direct UI dispatch.")
        actual=(src/"OriginalScene3DPreview.java").read_text()
        need(actual==expected,"production JNI binder differs from exact host signature fixture")
    for name in COPY_OWNER:exact(src/name,ROOT/"original-scene-android-egl-loop"/name)
    exact(src/"Scene3DOwnerRoutePort.java",ROOT/"original-scene-owner-route-glue/Scene3DOwnerRoutePort.java")
    export_map=(stage/"native/exports.map").read_bytes()
    need(hashlib.sha256(export_map).hexdigest()=="8692dc9f5b23750b2cd6483cde68db766470a64d845de8cd14603248236f0e6d",
         "entire exact old52 + new22 export map differs")
    exports=set(re.findall(r"^\s*(Java_\w+);\s*$",export_map.decode("ascii"),re.M))
    methods=re.findall(r"\b(?:public\s+)?static\s+native\s+[\w\[\]]+\s+(nativeScene\w+)\s*\(",actual)
    prefix="Java_io_opencore_voxelpreview_OriginalScene3DPreview_"
    need(len(exports)==74 and len(methods)==len(set(methods))==22 and
         {x for x in exports if x.startswith(prefix)}=={prefix+m for m in methods},
         "single 74-export map and new exact 22 JNI declarations mismatch")
    for name in COPY_OWNER+COPY_ROUTE+("Scene3DOwnerRoutePort.java",):
        need(not re.search(r"\b(?:static\s+)?native\s+[\w\[\]]+\s+\w+\s*\(",(src/name).read_text()),
             "unexpected duplicate JNI dispatch: "+name)
    m=ET.parse(stage/"android/AndroidManifest.xml").getroot()
    need(m.get("package")=="io.opencore.voxelpreview" and sorted(x.tag for x in m)==["application","uses-feature","uses-sdk"],"package or permission policy")
    app=m.find("application");need(app is not None and app.get(A+"allowBackup")=="false" and
        app.get(A+"usesCleartextTraffic")=="false","application policy")
    activities=app.findall("activity");need(len(activities)==len(list(app)),"unexpected application component");names={a.get(A+"name") for a in activities}
    interactive=phase in ("interactive-stage","interactive-release")
    wanted=OLD if phase=="pre-entry" else OLD|{NEW}
    version=("20","0.20.0") if phase=="pre-entry" else ("22","0.22.0") if phase=="interactive-release" else ("21","0.21.0")
    need(len(activities)==len(wanted) and names==wanted and
         (m.get(A+"versionCode"),m.get(A+"versionName"))==version,"activity/version set mismatch")
    for a in activities:
        if a.get(A+"name")==".LauncherActivity":
            need(a.get(A+"exported")=="true" and len(a.findall("intent-filter"))==1,"launcher export")
        else:need(a.get(A+"exported")=="false" and not a.findall("intent-filter"),"internal activity export")
    if phase!="pre-entry":
        if interactive:
            with tempfile.TemporaryDirectory(prefix="scene3d-interactive-source-gate-") as tmp:
                generated=pathlib.Path(tmp)/"interactive"
                subprocess.run([sys.executable,"-B",str(ROOT/"original-scene-interactive-ui-3d/prepare.py"),str(generated)],
                    check=True,timeout=30,stdout=subprocess.DEVNULL)
                for name in MANUAL+INTERACTIVE:exact(src/name,generated/name)
        else:
            for name in MANUAL:exact(src/name,ROOT/"original-scene-manual-activity-3d"/name)
        for name in MANUAL+(INTERACTIVE if interactive else ()):
            need(not re.search(r"\b(?:static\s+)?native\s+[\w\[\]]+\s+\w+\s*\(",(src/name).read_text()),
                 "unexpected duplicate native declaration")
        need(hashlib.sha256((src/"StreamingEntryGate.java").read_bytes()).hexdigest()==GATE_AFTER,
             "shared stream/bench/edit/3D exact gate extension mismatch")
        new_activity=next(a for a in activities if a.get(A+"name")==NEW)
        need(new_activity.get(A+"launchMode")=="singleTop","new activity launch-mode policy")
        l=(src/"LauncherActivity.java").read_text()
        need("launchScene3D" in l and "OriginalScene3DManualActivity" in l,"missing explicit launcher action")
        start=l.index("private void launchScene3D")
        reserve=l.index("slotGate.authorizeOpen(token)",start)
        need(reserve<l.index("OriginalScene3DManualActivity.open(this)",start) and
             reserve<l.index("OriginalScene3DManualActivity.resume(this)",start) and
             "OriginalScene3DManualActivity.cancelUnclaimed()" in l,
             "new launcher action missing exact reservation and explicit resume/cancel")
        if interactive:
            need(hashlib.sha256((src/"LauncherActivity.java").read_bytes()).hexdigest()=="8842500a616917d19fc7827ac97595395454f57864078bcae4943f0c2f34fba3",
                 "interactive launcher changed since exact approved 0.21 handoff")
    print("PASS exact "+("16 bridge/entry/interactive copies and shared gate" if interactive else "13 bridge/entry copies and shared gate" if phase=="release" else "10 bridge copies")+", one 74-export map/22 new native declarations, "+phase+" manifest policy")
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("stage",type=pathlib.Path)
    p.add_argument("--phase",choices=("pre-entry","release","interactive-stage","interactive-release"),required=True)
    a=p.parse_args();gate(a.stage.resolve(strict=True),a.phase)
if __name__=="__main__":main()
