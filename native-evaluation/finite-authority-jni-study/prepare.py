#!/usr/bin/env python3
"""Exact reviewed .25 Next native source closure; isolated F256 A/F/P generation."""
from pathlib import Path,PurePosixPath
import hashlib,sys,subprocess,zipfile,stat,json,shutil
here=Path(__file__).resolve().parent;prior=here.parent/'finite-authority-first-key-study'
def sha(b):return hashlib.sha256(b).hexdigest()
assert sha((prior/'results/SHA256SUMS').read_bytes())=='c217ec77fa5e90615007003826db30a11eea15704e93f636ef7093263ea7eca5'
subprocess.run(['sha256sum','--status','-c','results/SHA256SUMS'],cwd=prior,check=True)
archive=Path(sys.argv[1]).resolve();root=Path(sys.argv[2]).resolve();assert len(sys.argv)==3 and not root.exists()
assert sha(archive.read_bytes())=='6ff671a84234a031c35ff4f8f2937b52b98cc6cbf7213636277c3d809833d6d9'
root.mkdir();src=root/'source';src.mkdir()
with zipfile.ZipFile(archive) as z:
 m=json.loads(z.read('manifest.json'));assert (m['version'],m['native_archive_layout'],m['native_source_count'],m['jni_exports'])==('0.25.0','separate',331,126)
 assert sha(z.read('lib/arm64-v8a/libvoxelpreview.so'))==m['preview_lib_sha256']=='8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643'
 files=[];modes=[]
 for i in sorted(z.infolist(),key=lambda x:x.filename):
  if not i.filename.startswith('source/'):continue
  rel=i.filename[len('source/'):];p=PurePosixPath(rel);mode=i.external_attr>>16
  assert not p.is_absolute() and all(x not in ('','.','..')for x in p.parts) and str(p)==rel and stat.S_ISREG(mode)
  data=z.read(i);path=src/rel;assert not path.exists()
  path.parent.mkdir(parents=True,exist_ok=True);path.write_bytes(data);path.chmod(mode&0o777)
  files.append(f'{sha(data)}  {rel}\n');modes.append(f'{mode&0o777:o}  {rel}\n')
 assert len(files)==331 and sum(x.startswith('755  ')for x in modes)==44
 assert sha(''.join(files).encode())==m['native_closure_sha256']=='5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d'
 assert sha(''.join(modes).encode())==m['native_modes_sha256']=='bd7d9076727a467a904d47ea322be18206241ad522cb1cb5fc989b10ff287ac8'
(root/'source-closure.sha256').write_text(''.join(files));(root/'source-modes.tsv').write_text(''.join(modes))
binder=here.parent/'voxel-opt/android/src/io/opencore/voxelpreview/FiniteScene3DPreview.java'
decoder=here.parent/'multi-y-finite-ui/FiniteScene3DInfo.java'
assert sha(binder.read_bytes())=='1a5481682c4e27a67c75094f08efd352b0560e9f2d3b36602928bc63c83e558e'
assert sha(decoder.read_bytes())=='c1fc4f4d1af9e9720ce9ba210dbe0a4f9763a4008d409bb695d5c7952df7633c'
def rep(s,a,b):assert s.count(a)==1,a[:100];return s.replace(a,b)
for v in ('A','F','P'):
 g=root/v/'generated';g.parent.mkdir();subprocess.run([sys.executable,str(src/'native-evaluation/multi-y-finite-jni/prepare.py'),str(g)],check=True)
 # Host declaration differs from exact selected production Java only library name.
 assert (g/'tests/FiniteScene3DPreview.java').read_text().replace('loadLibrary("finite3d")','loadLibrary("voxelpreview")')==binder.read_text()
 shutil.copyfile(decoder,g/'tests/FiniteScene3DInfo.java')
 if v=='F':
  p=g/'owner.rs';s=p.read_text()
  keys='''    pub fn keys(self)->impl Iterator<Item=Key>{
        let r=i32::from(self.shape.r);
        (self.x-r..=self.x+r).flat_map(move|x|(self.y..self.y+i32::from(self.shape.h)).flat_map(move|y|(self.z-r..=self.z+r).map(move|z|Key{x,y,z})))
    }'''
  new='''    /// Exact first of x-outer/y-middle/z-inner Frame::keys on
    /// checked Frame/Shape. Retain Option nonempty check at caller.
    #[inline]pub(crate) fn first_key(self)->Option<Key>{
        if self.shape.h==0{return None}
        let r=i32::from(self.shape.r);Some(Key{x:self.x-r,y:self.y,z:self.z-r})
    }
'''
  p.write_text(rep(s,keys,new+keys))
  p=g/'original.rs';s=p.read_text();p.write_text(rep(s,'self.session.entry(self.frame().keys().next().expect("nonempty")).expect("committed").owner_id','self.session.entry(self.frame().first_key().expect("nonempty")).expect("committed").owner_id'))
 elif v=='P':
  p=g/'lib.rs';s=p.read_text();p.write_text(s+'\nmod authority_profile;\n')
  shutil.copyfile(here/'profile.rs',g/'authority_profile.rs')
  p=g/'original.rs';s=p.read_text()
  a='    pub fn owner_id(&self)->u64{self.session.entry(self.frame().keys().next().expect("nonempty")).expect("committed").owner_id}'
  p.write_text(rep(s,a,'''    pub fn owner_id(&self)->u64{
        crate::authority_profile::event(3);
        let key=self.frame().keys().next().expect("nonempty");crate::authority_profile::event(4);
        let id=self.session.entry(key).expect("committed").owner_id;crate::authority_profile::event(5);id
    }'''))
  p=g/'finite.rs';s=p.read_text();p.write_text(rep(s,' pub fn horizon(&self)->Horizon{Horizon{',' pub fn horizon(&self)->Horizon{crate::authority_profile::event(2);Horizon{'))
  p=g/'bridge.rs';s=p.read_text()
  s=rep(s,'pub(crate) fn info(s:i64)->R<[i64;INFO_LEN]>{','pub(crate) fn info(s:i64)->R<[i64;INFO_LEN]>{crate::authority_profile::event(0);')
  a='pub(crate) fn control(s:i64,g:i64,r:i64,d:i64,o:i64,kind:i32,dt:f32,x:f32,z:f32,yaw:f32,pitch:f32)->R<()>{'
  p.write_text(rep(s,a,a+'crate::authority_profile::event(1);'))
 print(v,'generated exact selected F256 binder source')
