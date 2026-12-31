#!/usr/bin/env python3
"""Generate isolated additive interactive source from exact frozen 0.21 manual."""
from pathlib import Path
import hashlib,sys,shutil,subprocess
here=Path(__file__).resolve().parent;base=here.parent/'original-scene-manual-activity-3d'
out=Path(sys.argv[1]).resolve();out.mkdir(parents=True,exist_ok=True);assert not any(out.iterdir())
p=base/'Scene3DManualSession.java';assert hashlib.sha256(p.read_bytes()).hexdigest()=='aee5f3343b602dd98ae6927a6407ebd5997ae232906e3013b5436f758bbd9b24'
subprocess.run([sys.executable,str(base/'prepare.py'),str(out)],check=True)
subprocess.run(['patch','--batch','--forward','--fuzz=0','-p0','-i',str(here/'manual-interactive.patch')],cwd=out,check=True)
for p in here.glob('*.java'):shutil.copyfile(p,out/p.name)
