#!/usr/bin/env python3
"""Disposable unrelated/missing/extra Java and nested output guards."""
from pathlib import Path
import shutil,subprocess,sys,tempfile
base=Path(sys.argv[1]);here=Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as t:
 d=Path(t);copy=d/"base";shutil.copytree(base,copy)
 f=copy/"src/io/opencore/voxelpreview/CreativeMaterials.java";old=f.read_bytes()
 cases=[]
 f.write_bytes(old+b"\n/* unrelated unreviewed addition */\n")
 cases.append(("unrelated",subprocess.run([sys.executable,str(here/"prepare.py"),str(copy),str(d/"changed")],capture_output=True,text=True)))
 f.write_bytes(old)
 extra=f.parent/"UnreviewedNative.java";extra.write_text("package io.opencore.voxelpreview; class UnreviewedNative { static native int run(); }")
 cases.append(("extra",subprocess.run([sys.executable,str(here/"prepare.py"),str(copy),str(d/"extra")],capture_output=True,text=True)))
 extra.unlink()
 cases.append(("nested",subprocess.run([sys.executable,str(here/"prepare.py"),str(copy),str(copy/"nested")],capture_output=True,text=True)))
 for key,result in cases:assert result.returncode!=0,key
 assert "source pin mismatch" in cases[0][1].stderr+cases[0][1].stdout
 assert "unreviewed Java source set" in cases[1][1].stderr+cases[1][1].stdout
 assert "scratch outside repo/base" in cases[2][1].stderr+cases[2][1].stdout
 assert not (d/"changed/android").exists() and not (d/"extra/android").exists() and not (copy/"nested").exists()
print("PASS 3 disposable unreviewed unrelated Java / extra native class / nested output refused")
