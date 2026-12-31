#!/usr/bin/env python3
"""Exact prior 3D owner + original editable/finite core; isolated profile only."""
from pathlib import Path
import sys,hashlib,shutil,subprocess
h=Path(__file__).resolve().parent;r=h.parent
out=Path(sys.argv[1]).resolve()
if out.exists():raise SystemExit("refuse preexisting tree")
def ck(p,d):
 if hashlib.sha256(p.read_bytes()).hexdigest()!=d:raise SystemExit("source pin mismatch "+str(p))
def manifest(p,d):
 ck(p/'results/SHA256SUMS',d)
 for row in (p/'results/SHA256SUMS').read_text().splitlines():
  x,f=row.split(maxsplit=1);ck(p/f,x)
base=r/'multi-y-finite-durable'
manifest(base,'2c837670b963b18b1a0bcd59073342013c884e80ea0c33426c2d9c05786756ac')
subprocess.run([sys.executable,str(base/'prepare.py'),str(out)],check=True)
for row in (base/'results/generated.sha256').read_text().splitlines():
 x,f=row.split(maxsplit=1);ck(out/f,x)
for f in ('profile.rs','counter.rs'):shutil.copyfile(h/f,out/f)
s=(out/'finite_main.rs').read_text()+'\nmod counter;mod profile;fn main(){profile::run();}\n'
(out/'profile_main.rs').write_text(s)
