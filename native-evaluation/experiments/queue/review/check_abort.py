#!/usr/bin/env python3
"""Compile the historical/modified abort body with original heap ordering and deterministic drop gate."""
import hashlib, os, subprocess, sys, tempfile
from pathlib import Path
if len(sys.argv)!=3: raise SystemExit("usage: python3 check_abort.py BASE_STREAMING_RS CANDIDATE_RS")
def raw(path,sha):
 b=Path(path).read_bytes();assert hashlib.sha256(b).hexdigest()==sha;return b.decode()
b=raw(sys.argv[1],"313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48")
c=raw(sys.argv[2],"8b3921c88f3e2c774c46fbdf70a6a4e20cfbf97de85ce4f78bc1c8c4c245a318")
def block(s,marker):
 a=s.index(marker);i=s.index("{",a);d=1
 while d:
  i+=1
  if s[i]=="{":d+=1
  if s[i]=="}":d-=1
 return s[a:i+1]
old=block(b,"pub fn abort_generation(");new=block(c,"pub fn abort_generation(")
assert b.replace(old,new,1)==c
assert b[b.index("struct Queued {"):b.index("struct Shared {")]==c[c.index("struct Queued {"):c.index("struct Shared {")]
src=(Path(__file__).parent/"abort_oracle.rs").read_text()
with tempfile.TemporaryDirectory() as tmp:
 out=Path(tmp)
 for is_new,body in [(False,old),(True,new)]:
  code=src.replace("/* ABORT */",body).replace("/* QUEUED */",b[b.index("struct Queued {"):b.index("struct Shared {")])
  f=out/"main.rs";f.write_text(code);exe=out/"test"
  subprocess.run([os.getenv("RUSTC","rustc"),"--edition=2024","-C","opt-level=2","-A","dead_code",str(f),"-o",str(exe)],check=True)
  subprocess.run([str(exe),"new" if is_new else "base"],check=True)
