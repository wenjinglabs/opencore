#!/usr/bin/env python3
"""Reject altered base owner/lifecycle dependencies before Android stage."""
from pathlib import Path
import shutil,subprocess,sys,tempfile
base=Path(sys.argv[1]);here=Path(__file__).resolve().parent
p=Path("src/io/opencore/voxelpreview")
names=("EditableScene3DManualActivity","EditableScene3DRoute","SurfaceHolderEglBridge","EditableScene3DOwnerPort","StreamingEntryGate")
with tempfile.TemporaryDirectory() as td:
    d=Path(td);copy=d/"base";shutil.copytree(base,copy)
    for name in names:
        f=copy/p/(name+".java");old=f.read_bytes()
        try:
            f.write_bytes(old+b"\n/* altered unreviewed base */\n")
            stage=d/name
            result=subprocess.run([sys.executable,str(here/"prepare.py"),str(copy),str(stage)],capture_output=True,text=True)
            assert result.returncode!=0 and "source pin mismatch" in result.stderr+result.stdout and name+".java" in result.stderr+result.stdout
            assert not (stage/"android").exists(),"unreviewed source reached Android stage"
        finally:f.write_bytes(old)
print("PASS 5 altered actual production base Activity/Route/Holder/OwnerPort/EntryGate rejected before candidate apply")
