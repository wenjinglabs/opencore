#!/usr/bin/env python3
"""Isolated future UI adapter over frozen reviewed coordinator, no production."""
from pathlib import Path
import hashlib,sys,shutil,subprocess
here=Path(__file__).resolve().parent;base=here.parent/'original-scene-interactive-3d'
out=Path(sys.argv[1]).resolve();out.mkdir(parents=True,exist_ok=True);assert not any(out.iterdir())
pins={
 base/'Scene3DInteractive.java':'87e8f066b0f2832732593915e724dc18fc84223fc0b1a0055a43fc60da199522',
 base/'manual-interactive.patch':'d27a83ab2c3b632226e1dbff251c5cd0752371486c4617637688a0e9481c8e18',
 here.parent/'original-scene-manual-activity-3d/OriginalScene3DManualActivity.java':'5a35f1d9de2abfd446cb39d0639ea241688c8a2139c770d2b0bdde965583f315',
}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,"exact source pin "+str(p)
subprocess.run([sys.executable,str(base/'prepare.py'),str(out)],check=True)
subprocess.run(['patch','--batch','--forward','--fuzz=0','-p0','-i',str(here/'activity-interactive.patch')],cwd=out,check=True)
for p in here.glob('*.java'):shutil.copyfile(p,out/p.name)
