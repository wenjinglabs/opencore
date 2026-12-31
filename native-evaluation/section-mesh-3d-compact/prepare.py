#!/usr/bin/env python3
"""Fresh generated build, original mesh frozen and byte pinned."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
R=Path(__file__).resolve().parent; BASE=R.parent/'section-mesh-3d'
PINS={"mesh3.rs":"40d08903e8ead5de76575d27eba736a65ef836f4ac603c0dbef156a9167f0c28","diagnostic.rs":"f14dcf819653a04ad170f40c93c065057c50c15f383fa3b0cda2086cb32b0bdb","prepare.py":"d90fc353db2dd2fe881a5cb6c996727488144b529dfcd1dbd974e040aa6a262a","verify-gles.rs":"97657e3884c1d5b7a0a4c51d3d95f2607afc3ffa1f4cbaa26dc5d140dc896959","fixtures.rs":"006f9468f2780886b6e1e76c675896857a180adf79fec67ed6d3f9344cd4b53c","reference.rs":"3e5ab56ee4dfb15d5904a2a76991e4f36875d8d7078423480853ba97f1a5ca12","modules.rs":"c5fa2eed3cd3bc7a8f30d97563e37153e40fac6dcb47bf523a6f0a668a97f075"}
if len(sys.argv)!=2:raise SystemExit('usage: prepare.py out')
for f,h in PINS.items():
 if hashlib.sha256((BASE/f).read_bytes()).hexdigest()!=h:raise SystemExit('pin mismatch '+f)
out=Path(sys.argv[1]).resolve();subprocess.run([sys.executable,str(BASE/'prepare.py'),str(out)],check=True)
# Add the independent packed emitter in the generated copy only; same exact
# private live-view checker/Palette/indexed-neighbor reads as baseline.
with (out/'mesh3.rs').open('a') as f:f.write('\ninclude!("compact.rs");\n')
for f in R.glob('*.rs'):shutil.copyfile(f,out/f.name)
# Shared camera and host EGL context test helpers from pinned base gates.
s=(BASE/'verify-gles.rs').read_text();c=s[s.index('fn dot('):s.index('fn compare(')]
(out/'cameras.rs').write_text(c)

s=(R/"verify-compact-gles.rs").read_text();(out/"context.rs").write_text(s[s.index("struct Context"):s.index("fn compare(")].replace('println!("GL_RENDERER,{}"','eprintln!("GL_RENDERER,{}"'))
