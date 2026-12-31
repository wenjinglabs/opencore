#!/usr/bin/env python3
"""Generate from exact independently reviewed complete cache, no source edit."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
R=Path(__file__).resolve().parent;BASE=R.parent/'section-mesh-3d-cache'
PINS={'cache.rs':'4dfe72bc2223ef46fbd3ab45ac72ff8254862513df6dbbc8df94cd944dc673c9','prepare.py':'74a9755c4d0e9c010c3f3cadb825950552781ff564925c92cb7a4336929a22b3'}
if len(sys.argv)!=2:raise SystemExit('usage: prepare.py NEW_OUTDIR')
for f,h in PINS.items():
 if hashlib.sha256((BASE/f).read_bytes()).hexdigest()!=h:raise SystemExit('pin mismatch '+f)
out=Path(sys.argv[1]).resolve();subprocess.run([sys.executable,str(BASE/'prepare.py'),str(out)],check=True)
with (out/'packed_gl.rs').open('a') as f:f.write('\ninclude!("selective.rs");\n')
for f in R.glob('*.rs'):shutil.copyfile(f,out/f.name)
