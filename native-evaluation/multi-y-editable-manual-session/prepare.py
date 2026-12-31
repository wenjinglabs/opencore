#!/usr/bin/env python3
"""Frozen D224 owner glue plus distinct shared launcher mode in scratch."""
import hashlib,subprocess,sys
from pathlib import Path
r=Path(__file__).resolve().parent
out=Path(sys.argv[1]).resolve()
if out.is_relative_to(r.parent.parent):raise SystemExit("scratch outside source repo only")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch only")
p=r.parent/"multi-y-editable-owner-route-glue"
pins={"prepare.py":"ebfff0128dce6ccb318cb43c6bc3826b5ef5aa17f5441635b44d2618c0e4f450",
      "EditableScene3DCpuPort.java":"e987e25e6555e02ad9d3ffd94e6b0cf907cb3a8a2c77174e1d0de4e7876eedbf",
      "EditableScene3DExecution.java":"eaa3e7236f1cab855de1ce9763044234fdaaa26091b406d1ca03ed17bb88c076",
      "EditableScene3DOwnerPort.java":"842c06289801e4004ccd99d87c2a572026285ae239d2ba5f0bac87c3611542d9",
      "EditableScene3DJniCalls.java":"925effbde2c09e063ce0bbbee165b382e7cd67c2c4b31ea33c2c552a763f160e"}
for name,sha in pins.items():
    if hashlib.sha256((p/name).read_bytes()).hexdigest()!=sha:raise SystemExit("owner glue source pin mismatch "+name)
subprocess.run([sys.executable,str(p/"prepare.py"),str(out)],check=True)
generated={"EditableScene3DInfo.java":"71282587e9a6e7acd4ac34a5ddd29338dce5b10873aea1d054a4f767ea28334a",
           "EditableScene3DRoute.java":"542dbeaba39faec81c7734b205e03fa07c42a14f718780f1efd15e327dd93a53",
           "EglOwnerLoop.java":"9e4255d858237e8ea151c0060271a7e3b168004625c9e0c4730578d65610a743"}
for name,sha in generated.items():
    if hashlib.sha256((out/name).read_bytes()).hexdigest()!=sha:raise SystemExit("owner glue generated pin mismatch "+name)
s=r.parent/"voxel-opt/android/src/io/opencore/voxelpreview/StreamingEntryGate.java";b=s.read_bytes()
if hashlib.sha256(b).hexdigest()!="1cebc3f56c22f6b104ffca6f10a24c02fcc7f4b889c54d181aeb6901b07c8a12":raise SystemExit("shared gate pin mismatch")
needle=b"enum Mode { ROAM,BENCHMARK,EDITABLE,SCENE3D }"
if b.count(needle)!=1:raise SystemExit("shared gate anchor mismatch")
(out/"StreamingEntryGate.java").write_bytes(b.replace(needle,b"enum Mode { ROAM,BENCHMARK,EDITABLE,SCENE3D,EDITABLE3D }"))
