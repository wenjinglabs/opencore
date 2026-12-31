#!/usr/bin/env python3
"""Exact canonical .23/.24 independent RO/D224 sources, selective epoch row experiment only."""
from pathlib import Path
import sys,hashlib,subprocess,shutil
h=Path(__file__).resolve().parent
root=Path(sys.argv[1]).resolve()
out=Path(sys.argv[2]).resolve()
prior=root/'native-evaluation/scene3-common-023'
def sha(f):return hashlib.sha256(f.read_bytes()).hexdigest()
manifest=prior/'results/prior-native-source.sha256'
assert sha(manifest)=='4e1f900db7da9288d8c85f6126b6aae4989a0b907776a5032751fa38de539ddd'
assert len(manifest.read_text().splitlines())==272
for l in manifest.read_text().splitlines():
 d,f=l.split(maxsplit=1)
 assert sha(root/f)==d,f
out.mkdir(parents=True,exist_ok=False)
ne=root/'native-evaluation'
for route,source in [('readonly','original-scene-present-jni-3d'),('edit3','multi-y-editable-jni')]:
 a=out/route;b=out/(route+'-B')
 subprocess.run([sys.executable,str(ne/source/'prepare.py'),str(a)],check=True)
 shutil.copytree(a,b)
 def normalized(x):
  return x.replace(('#[path="'+str(a)+'/').encode(),('#[path="'+str(b)+'/').encode())
 for f in b.rglob('*.rs'):
  x=f.read_bytes().replace(('#[path="'+str(a)+'/').encode(),('#[path="'+str(b)+'/').encode())
  if x!=f.read_bytes():f.write_bytes(x)
 p=b/'presenter.rs';s=p.read_text()
 before='  let mut rows=[None;SECTIONS];let mut total=0usize;'
 old='''   let st=mesh3::build(o,&self.palette,&sig,&mut scratch,self.budget.vertex_limit,Path::Indexed).map_err(|_|RenderError::Mesh)?;
   if scratch.len()!=st.known_faces as usize*6{return Err(RenderError::Mesh)}
   let bytes=scratch.len().checked_mul(24).ok_or(RenderError::Overflow)?;'''
 rows='\n'.join(x for x in (h/'reuse-rows.rs').read_text().splitlines() if not x.startswith('//'))
 build='\n'.join(x for x in (h/'reuse-build.rs').read_text().splitlines() if not x.startswith('//'))
 assert s.count(before)==1 and s.count(old)==1
 s=s.replace(before,rows+'\n'+before).replace(old,build)
 p.write_text(s)
 diff=[str(f.relative_to(a))for f in a.rglob('*')if f.is_file() and normalized(f.read_bytes())!=(b/f.relative_to(a)).read_bytes()]
 assert diff==['presenter.rs'],(route,diff)
 assert sorted(str(f.relative_to(a))for f in a.rglob('*')if f.is_file())==sorted(str(f.relative_to(b))for f in b.rglob('*')if f.is_file())
 print(f'PASS {route} exact canonical source; sole changed presenter.rs',sha(b/'presenter.rs'))
