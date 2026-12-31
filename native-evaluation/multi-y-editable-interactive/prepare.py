#!/usr/bin/env python3
"""Generate isolated interactive extension of exact approved manual session."""
from pathlib import Path
import hashlib, shutil, subprocess, sys
r=Path(__file__).resolve().parent; out=Path(sys.argv[1]).resolve()
if out.is_relative_to(r.parent.parent):raise SystemExit("scratch outside source repo only")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch only")
base=r.parent/"multi-y-editable-manual-session"
def pin(path,sha):
    if hashlib.sha256(path.read_bytes()).hexdigest()!=sha:raise SystemExit("source pin mismatch "+path.name)
pin(base/"prepare.py","9e56db810428c199f0f25af9cd82b07cbc6534a85e2af798e9e62fd95329580d")
pin(base/"EditableScene3DManualSession.java","a3065abbfad94aa80f1694ed6b94a48ceea4d5e5b9f2a5b5ba2d9c1ffad2058e")
pin(base/"EditableScene3DEntryHandoff.java","fafdd7c62d2009489b1fbe1fd49debe708cfc9cb3c78f20d0095dd583caef14c")
# The reviewed gate is now present in .23 production. Preserve historical
# predecessor authentication; accept only those exact already-generated
# bytes after proving their unique enum reversal is the exact predecessor.
gate=r.parent/"voxel-opt/android/src/io/opencore/voxelpreview/StreamingEntryGate.java"
old="1cebc3f56c22f6b104ffca6f10a24c02fcc7f4b889c54d181aeb6901b07c8a12"
new="2152583019ceb4fdef29842ae6f6d6550d3866df64eb7281ca77ed0803643cc0"
b=gate.read_bytes();g=hashlib.sha256(b).hexdigest()
if g==old:
    subprocess.run([sys.executable,str(base/"prepare.py"),str(out)],check=True)
elif g==new:
    current=b"enum Mode { ROAM,BENCHMARK,EDITABLE,SCENE3D,EDITABLE3D }"
    previous=b"enum Mode { ROAM,BENCHMARK,EDITABLE,SCENE3D }"
    if b.count(current)!=1 or hashlib.sha256(b.replace(current,previous)).hexdigest()!=old:
        raise SystemExit("reviewed gate predecessor proof mismatch")
    glue=r.parent/"multi-y-editable-owner-route-glue"
    for name,sha in {
      "prepare.py":"ebfff0128dce6ccb318cb43c6bc3826b5ef5aa17f5441635b44d2618c0e4f450",
      "EditableScene3DCpuPort.java":"e987e25e6555e02ad9d3ffd94e6b0cf907cb3a8a2c77174e1d0de4e7876eedbf",
      "EditableScene3DExecution.java":"eaa3e7236f1cab855de1ce9763044234fdaaa26091b406d1ca03ed17bb88c076",
      "EditableScene3DOwnerPort.java":"842c06289801e4004ccd99d87c2a572026285ae239d2ba5f0bac87c3611542d9",
      "EditableScene3DJniCalls.java":"925effbde2c09e063ce0bbbee165b382e7cd67c2c4b31ea33c2c552a763f160e"}.items():pin(glue/name,sha)
    subprocess.run([sys.executable,str(glue/"prepare.py"),str(out)],check=True)
    for name,sha in {
      "EditableScene3DInfo.java":"71282587e9a6e7acd4ac34a5ddd29338dce5b10873aea1d054a4f767ea28334a",
      "EditableScene3DRoute.java":"542dbeaba39faec81c7734b205e03fa07c42a14f718780f1efd15e327dd93a53",
      "EglOwnerLoop.java":"9e4255d858237e8ea151c0060271a7e3b168004625c9e0c4730578d65610a743"}.items():pin(out/name,sha)
    (out/"StreamingEntryGate.java").write_bytes(b)
else:raise SystemExit("unknown shared gate source pin")
pin(out/"StreamingEntryGate.java",new)
for name in ("EditableScene3DManualSession.java","EditableScene3DEntryHandoff.java"):
    shutil.copyfile(base/name,out/name)
subprocess.run(["patch","--batch","--forward","--fuzz=0","-p0","-i",str(r/"manual-interactive.patch")],cwd=out,check=True)
# Exact generated extension and existing touch-input source are pinned.
pin(out/"EditableScene3DManualSession.java","04eb005d0a11f7bf29c29da50647e536551dc1036a6cba1ac1cf1a3a0f6a01c6")
touch=r.parent/"original-scene-interactive-ui-3d/Scene3DTouchInput.java"
pin(touch,"4c9f61f1c449bc04f0299931a542d20f9b866606398df18d15160751d344f446")
shutil.copyfile(touch,out/touch.name)
