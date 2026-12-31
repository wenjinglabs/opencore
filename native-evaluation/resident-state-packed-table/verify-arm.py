#!/usr/bin/env python3
"""Compare exact A/B reused normal scoped ARM output and fresh packed C."""
import sys,hashlib,re
from pathlib import Path
a,b,c=map(Path,sys.argv[1:4])
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert sha(a/'libresidentproof.so')=='9289bc7a2f2868da06940a233d00adb348afd50b6f223b80bcbbc67bdb620b8a'
assert sha(b/'libresidentproof.so')=='d40a8a32b2276d1617a21be49a75a41e730dab071b8ebc2ffef0372ec529a40f'
for route in ('ro','ed','fi'):
 x,y=b/route/'generated',c/route/'generated'
 f0={p.relative_to(x)for p in x.rglob('*')if p.is_file()};f1={p.relative_to(y)for p in y.rglob('*')if p.is_file()}
 assert f1-f0=={Path('state-registry-v2/packed-text.txt'),Path('state-registry-v2/packed-offsets.rs')} and not f0-f1
 paths=[];changed=[]
 for p in sorted(f0):
  u,v=(x/p).read_bytes(),(y/p).read_bytes()
  if u==v:continue
  if u.replace(str(b).encode(),b'@ARM@')==v.replace(str(c).encode(),b'@ARM@'):paths.append(str(p))
  else:changed.append(str(p))
 assert changed==['state-registry-v2/registry.rs']
 print(f'{route} exact B common source {len(f0)} files; {len(f0)-len(paths)-1} literal same, {len(paths)} path-only {paths}; two new packed text/offset leaves, sole existing registry leaf B={sha(x/changed[0])} C={sha(y/changed[0])}')
xs=[];deps=[];sizes=[]
for arm,d in zip('ABC',(a,b,c)):
 p=d/'libresidentproof.so';s=(d/'elf.txt').read_text();e={v.split()[-1]for v in(d/'exports.txt').read_text().splitlines()}
 assert len(e)==74 and e==set(re.findall(r'\b(Java_\w+);',(d/'exports.map').read_text()))
 dep=set(re.findall(r'Shared library: \[([^]]+)\]',s));assert dep=={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'}
 loads=re.findall(r'^\s+LOAD\s+.*',s,re.M);assert len(loads)==4 and all(x.endswith('0x4000')for x in loads)
 assert 'AArch64'in s and 'TEXTREL'not in s and re.search(r'GNU_STACK.*\bRW\b',s)
 xs.append(e);deps.append(dep)
 sec={}
 for l in (d/'size.txt').read_text().splitlines():
  v=l.split()
  if len(v)==3 and v[0].startswith('.')and v[1].isdigit():sec[v[0]]=int(v[1])
 sizes.append((p.stat().st_size,sec))
 print(f'{arm} exact scoped74 JNI normal ARM64 API29, 4×16KiB LOAD, GNU_STACK RW, six deps, no TEXTREL; {p.stat().st_size} file bytes SHA256={sha(p)}')
assert xs[0]==xs[1]==xs[2] and deps[0]==deps[1]==deps[2]
print('Same exact dynamic export names/dependencies A/B/C; B/C fixed immutable state table layout only. Existing A/B exact prior artifact hashes verified.')
print('Linked file/section bytes (not physical resident memory): A B C B-A C-A C-B')
def row(k,xyz):a,b,c=xyz;print(k,a,b,c,b-a,c-a,c-b)
row('file',[v[0]for v in sizes])
for k in ('.text','.rodata','.data.rel.ro','.rela.dyn','.data','.bss','.gcc_except_table','.eh_frame'):
 row(k,[v[1].get(k,0)for v in sizes])
