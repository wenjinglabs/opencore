#!/usr/bin/env python3
"""Exact before/after generated sources, ARM artifacts, synthetic trace bytes.
Do not publish raw traces, synthetic store bytes or host/ARM binaries."""
import hashlib,re,sys
from pathlib import Path
a,c1,c2=map(Path,sys.argv[1:4]);dirs=[a,c1,c2]
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def compare_files(paths):
 base=paths[0].read_bytes()
 if not all(x.read_bytes()==base for x in paths[1:]):raise AssertionError(('different exact bytes',paths[0].name))
def compare_gen(pointer,expected):
 roots=[Path((x/pointer).read_text().strip())for x in dirs]
 files=[{str(p.relative_to(t)):p for p in t.rglob('*')if p.is_file()}for t in roots];assert files[0].keys()==files[1].keys()==files[2].keys()
 def canonical(i,p):
  return p.read_bytes().replace(str(roots[i]).encode(),b'<generated>').replace(str(dirs[i]/'source').encode(),b'<source>').replace(str(dirs[i]/'arm').encode(),b'<build>')
 diff=set()
 for k in files[0]:
  u,v,w=[canonical(i,files[i][k])for i in range(3)]
  assert v==w,(pointer,k,'C independently differs')
  if u!=v:diff.add(k);print(pointer,k,hashlib.sha256(u).hexdigest(),hashlib.sha256(v).hexdigest())
 assert diff==expected,(pointer,diff)
 print('PASS',pointer,len(files[0]),'generated relative leaves; C1/C2 exact and A only intended',sorted(diff))
compare_gen('generated-pointer',{'generator.rs','original.rs'})
compare_gen('readonly-pointer',set())
for key in ['source-closure.sha256','source-modes.txt','aux-proof.sha256']:compare_files([x/'source'/key for x in dirs])
for s in ['libvoxelpreview.a','libstreaming_preview.a','libeditable_streaming.a','libscene3_preview.a','libeditable_scene3d.a']:
 compare_files([x/'arm'/s for x in dirs]);print('PASS unchanged old canonical ARM archive',s,sha(a/'arm'/s))
for s in ['libfinite_scene3d.a','libvoxelpreview.so']:
 compare_files([x/'arm'/s for x in (c1,c2)]);print('PASS independently built C canonical ARM',s,sha(c1/'arm'/s))
assert sha(a/'arm/libvoxelpreview.so')=='8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643'
if len(sys.argv)>4:
 # Actual raw trace compare is byte equality, not hash-only. Repo summary
 # emits only synthetic relative record name, length and digest.
 traces=list(map(Path,sys.argv[4:]));maps=[{p.name:p for p in t.iterdir()if p.is_file()}for t in traces]
 assert all(m.keys()==maps[0].keys()for m in maps)
 n=0;total=0
 for k in sorted(maps[0]):
  paths=[m[k]for m in maps];compare_files(paths);s=paths[0].stat().st_size;total+=s;n+=1
  print(k,s,sha(paths[0]))
 print('PASS exact raw trace records',n,'bytes',total,'variants',len(traces))
