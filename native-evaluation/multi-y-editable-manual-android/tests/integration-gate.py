#!/usr/bin/env python3
"""Check precise source delta, entry reservation, and manifest. No APK."""
from pathlib import Path
import hashlib,json,re,sys,xml.etree.ElementTree as E
root=Path(sys.argv[1]);base=Path(sys.argv[2]);target=root/"android";ns="{http://schemas.android.com/apk/res/android}"
p=json.loads((root/"integration-gate.json").read_text())
src=target/"src/io/opencore/voxelpreview";old=base/"src/io/opencore/voxelpreview"
assert len(p["added"])==12 and set(p["replaced"])=={"EglOwnerLoop.java","StreamingEntryGate.java","LauncherActivity.java"} and p["unchanged_version"]
for name,digest in p["sha256"].items():assert hashlib.sha256((src/name).read_bytes()).hexdigest()==digest
oldfiles={f.relative_to(base/"src"):f for f in (base/"src").rglob("*") if f.is_file()}
newfiles={f.relative_to(target/"src"):f for f in (target/"src").rglob("*") if f.is_file()}
assert not oldfiles.keys()-newfiles.keys() and {f.name for f in newfiles.keys()-oldfiles.keys()}==set(p["added"])
assert {f.name for f in oldfiles.keys()&newfiles.keys() if oldfiles[f].read_bytes()!=newfiles[f].read_bytes()}==set(p["replaced"])
manifest=E.parse(target/"AndroidManifest.xml").getroot();original=E.parse(base/"AndroidManifest.xml").getroot()
assert manifest.attrib==original.attrib and len(manifest.findall("application/activity"))==8 and not manifest.findall("uses-permission")
expect=manifest.findall("application/activity")[-1]
assert expect.attrib=={ns+"name":".EditableScene3DManualActivity",ns+"exported":"false",ns+"launchMode":"singleTop",ns+"configChanges":"orientation|screenSize|keyboardHidden"} and len(expect)==0
anchor=b'        <activity android:name=".OriginalScene3DManualActivity" android:exported="false" android:launchMode="singleTop"/>'
insert=b'\n        <activity android:name=".EditableScene3DManualActivity" android:exported="false" android:launchMode="singleTop"\n            android:configChanges="orientation|screenSize|keyboardHidden"/>'
original_raw=(base/"AndroidManifest.xml").read_bytes()
assert original_raw.count(anchor)==1 and (target/"AndroidManifest.xml").read_bytes()==original_raw.replace(anchor,anchor+insert,1)
assert [a.get(ns+"name") for a in manifest.findall("application/activity") if a.get(ns+"exported")=="true"]==[".LauncherActivity"]
s=(src/"LauncherActivity.java").read_text()
a=s[s.index("    private void launchEditable3D(){"):s.index("    private void refreshEditable3D(){")]
assert a.index("slotGate.beginOpenPreview()")<a.index("slotGate.authorizeOpen(token)")<a.index("EditableScene3DManualActivity.resume(this)")
assert "resume!=retained" in a and "EditableScene3DManualActivity.canResume()" in a and "StreamingPreviewLaunch.GATE.busy()" in a
assert "if(!started){slotGate.launchFailed(token);renderSlots();" in a
assert "EditableScene3DManualActivity.cancelUnclaimed();" in s and "editable3DPreview.setOnClickListener(v->launchEditable3D());" in s
# Old game/preview launch and all old slot mutations unchanged, not refactored.
oldtext=(old/"LauncherActivity.java").read_text()
for begin,end in [("    private void launchEditable(","    private void openStreamingPreview("),("    private void openStreamingPreview(","    private void openSlot("),("    private void openSlot(","    private void launchScene3D("),("    private void launchScene3D(","    private void refreshScene3D(")]:
 assert oldtext[oldtext.index(begin):oldtext.index(end)]==s[s.index(begin):s.index(end)]
assert p["manifest_sha256"]==hashlib.sha256((target/"AndroidManifest.xml").read_bytes()).hexdigest()
print("PASS private exact eighth Activity nonexported/singleTop/configChanges/no filter, sole old launcher, explicit resume/create recheck + WorldSlotGate authorize/rollback, old launch paths unchanged")
