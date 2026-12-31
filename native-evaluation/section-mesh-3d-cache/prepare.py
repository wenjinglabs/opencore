#!/usr/bin/env python3
"""Fresh generated actual 3D owner/mesh/packed renderer + isolated cache."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
R=Path(__file__).resolve().parent;BASE=R.parent/'section-mesh-3d-compact'
PINS={'prepare.py':'cdbb415b8644a8d818af6d1692f43239444874964ec45da0aebed4d85ee9594f','compact.rs':'41c71a929de5144fe9293f15653096005a1a99768724c23dfbef2328c543418b','packed_gl.rs':'f9aa9e1b0bc54505ab2548a97ce7be43742357cb676db3c821299b3332eae4d8','verify-compact-gles.rs':'6a114f9ad98c489cfc85054a7e848221e09bd8f037aa5dfb24c6dca8e8e74e6d'}
if len(sys.argv)!=2:raise SystemExit('usage: prepare.py NEW_OUTDIR')
for f,h in PINS.items():
 if hashlib.sha256((BASE/f).read_bytes()).hexdigest()!=h:raise SystemExit('pin mismatch '+f)
out=Path(sys.argv[1]).resolve();subprocess.run([sys.executable,str(BASE/'prepare.py'),str(out)],check=True)
# Reuse private same shader/GL check primitives via generated include only.
with (out/'packed_gl.rs').open('a') as f:f.write('\ninclude!("cache.rs");\n')
for f in R.glob('*.rs'):shutil.copyfile(f,out/f.name)
