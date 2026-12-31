#!/usr/bin/env python3
"""Exact reviewed private-front copy + independent EGL default-color extension."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
R=Path(__file__).resolve().parent;BASE=R.parent/'original-scene-front-blit'
PINS={'prepare.py':'9e6f65f599493657b542a404b347a0080fa456ae3615dc757ac8d19264343698','transfer.rs':'0eb71f34a04314b1cf1d46bd93ed0316fda007661889677e1226ff6fb90b13f2','service-transfer.rs':'ca8c5db97cbd4ee383b89d5b534acde7729d19f8f3b88d46842411dbdfdd85f3'}
if len(sys.argv)!=2:raise SystemExit('usage: prepare.py NEW_OUTDIR')
for f,h in PINS.items():
 if hashlib.sha256((BASE/f).read_bytes()).hexdigest()!=h:raise SystemExit('pin mismatch '+f)
out=Path(sys.argv[1]).resolve();subprocess.run([sys.executable,str(BASE/'prepare.py'),str(out)],check=True)
with (out/'presenter.rs').open('a') as f:f.write('\ninclude!("default-present.rs");\n')
with (out/'service.rs').open('a') as f:f.write('\ninclude!("service-present.rs");\n')
for f in R.glob('*.rs'):shutil.copyfile(f,out/f.name)
