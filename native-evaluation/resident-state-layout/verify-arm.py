#!/usr/bin/env python3
"""Exact scoped normal ARM output/source closure and section-size evidence."""
import sys,hashlib,re
from pathlib import Path
w=Path(sys.argv[1])
a,b=w/'A',w/'B'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
for r in ('ro','ed','fi'):
 x,y=a/r/'generated',b/r/'generated'
 files={f.relative_to(x)for f in x.rglob('*')if f.is_file()}
 assert files=={f.relative_to(y)for f in y.rglob('*')if f.is_file()}
 path=[];changed=[]
 for f in sorted(files):
  u,v=(x/f).read_bytes(),(y/f).read_bytes()
  if u==v:continue
  if u.replace(str(a).encode(),b'@ARM@')==v.replace(str(b).encode(),b'@ARM@'):path.append(str(f))
  else:changed.append(str(f))
 assert changed==['state-registry-v2/registry.rs'],(r,changed)
 print(f'{r} exact generated source {len(files)} files; {len(files)-len(path)-1} literal equal, {len(path)} generated path-only {path}; sole registry leaf A={sha(x/changed[0])} B={sha(y/changed[0])}')
exports=[];depl=[];sizes=[]
for arm,d in [('A',a),('B',b)]:
 f=d/'libresidentproof.so';s=(d/'elf.txt').read_text();e={l.split()[-1]for l in(d/'exports.txt').read_text().splitlines()}
 assert len(e)==74 and e==set(re.findall(r'\b(Java_\w+);',(d/'exports.map').read_text()))
 dep=set(re.findall(r'Shared library: \[([^]]+)\]',s));assert dep=={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'}
 loads=re.findall(r'^\s+LOAD\s+.*',s,re.M);assert len(loads)==4 and all(x.endswith('0x4000')for x in loads)
 assert 'AArch64'in s and 'TEXTREL'not in s and re.search(r'GNU_STACK.*\bRW\b',s)
 exports.append(e);depl.append(dep)
 sec={}
 for l in (d/'size.txt').read_text().splitlines():
  v=l.split()
  if len(v)==3 and v[0].startswith('.')and v[1].isdigit():sec[v[0]]=int(v[1])
 sizes.append((f.stat().st_size,sec))
 print(f'{arm} exact scoped74 JNI normal ARM64 API29, 4×16KiB LOAD, GNU_STACK RW, six deps, no TEXTREL; {f.stat().st_size} file bytes SHA256={sha(f)}')
assert exports[0]==exports[1] and depl[0]==depl[1]
print('Same exact dynamic export names and dependencies A/B.')
print('Linked file/section bytes (not memory PSS):')
print('file',sizes[0][0],sizes[1][0],sizes[1][0]-sizes[0][0])
for k in ('.text','.rodata','.data.rel.ro','.rela.dyn','.data','.bss','.gcc_except_table','.eh_frame'):
 x,y=[v[1].get(k,0)for v in sizes]
 print(k,x,y,y-x)
