#!/usr/bin/env python3
"""Execute release_columns + its actual caller's lock/drop slice using mock jobs."""
import hashlib, os, subprocess, sys, tempfile
from pathlib import Path
if len(sys.argv)!=3:raise SystemExit("usage: python3 check_unload.py ORIGINAL_STREAMING_RS UNLOAD_RS")
srcs=[]
for fname,sha in zip(sys.argv[1:],["313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48","c2b22ef4b6c72007536f3aadaf3344dc69dc70ebcfdfef45afa0e3b2cfb1d9cd"]):
 raw=Path(fname).read_bytes();assert hashlib.sha256(raw).hexdigest()==sha;srcs.append(raw.decode())
def block(s,marker):
 a=s.index(marker);i=s.index("{",a);d=1
 while d:
  i+=1
  if s[i]=="{":d+=1
  if s[i]=="}":d-=1
 return s[a:i+1]
with tempfile.TemporaryDirectory() as d:
 p=Path(d)/"main.rs"; exe=Path(d)/"probe"
 for i,s in enumerate(srcs):
  assert block(s,"impl Ord for Queued")==block(srcs[0],"impl Ord for Queued")
  w=block(s,"pub fn forget_columns(")
  beg=w.index("        "+("let retired = if" if i else "if !gone.is_empty()"))
  lock=w[beg:w.index("        for &(x, z) in gone",beg)]
  if i: assert 'drop(retired);' in lock
  pre=(Path(__file__).parent/"abort_oracle.rs").read_text()
  # Only original stand-in/drop gate definitions are reused. Not the previous candidate.
  pre=pre[:pre.index("struct Jobs(Cell)")].replace("/* QUEUED */",s[s.index("struct Queued {"):s.index("struct Shared {")])
  body=(Path(__file__).parent/"unload_oracle.rs").read_text().replace("/* HELPER */",block(s,"fn release_columns(")).replace("/* LOCK */",lock)
  p.write_text(pre.replace("AtomicUsize,Ordering","AtomicUsize")+body);subprocess.run([os.getenv("RUSTC","rustc"),"--edition=2024","-C","opt-level=2","-A","dead_code",str(p),"-o",str(exe)],check=True)
  subprocess.run([str(exe),"candidate" if i else "base"],check=True)
