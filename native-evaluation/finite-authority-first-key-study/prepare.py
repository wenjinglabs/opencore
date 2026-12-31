#!/usr/bin/env python3
"""Actual original A, P horizon attribution, F exact first-key only."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
here=Path(__file__).resolve().parent;base=here.parent/'finite-control-math-study';prior=here.parent/'finite-camera-only-study'
pins={base/'results/SHA256SUMS':'06595184adcd72aad91c1df0d9a3ecb7efb0a4db5aa890ea6589be5196cf0a6f',
      base/'prepare.py':'425defa559a727f8a1786e6bddfc7b555e89fbc9eab05f8cbf118f631d8fb675',
      prior/'results/SHA256SUMS':'1afd274839fede839640aee2fbd24d91d615588fed57ec02b3475089c6810326'}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,str(p)
for d in (base,prior):subprocess.run(['sha256sum','--status','-c','results/SHA256SUMS'],cwd=d,check=True)
out=Path(sys.argv[1]).resolve();v=sys.argv[2];assert v in ('A','P','F') and len(sys.argv)==3
subprocess.run([sys.executable,str(base/'prepare.py'),str(out),'A'],check=True)
def rep(s,a,b):assert s.count(a)==1,a[:100];return s.replace(a,b)
p=out/'owner.rs';s=p.read_text()
keys='''    pub fn keys(self)->impl Iterator<Item=Key>{
        let r=i32::from(self.shape.r);
        (self.x-r..=self.x+r).flat_map(move|x|(self.y..self.y+i32::from(self.shape.h)).flat_map(move|y|(self.z-r..=self.z+r).map(move|z|Key{x,y,z})))
    }'''
assert s.count(keys)==1
if v=='F':
 new='''    /// Exact first of x-outer/y-middle/z-inner Frame::keys on
    /// checked Frame/Shape. Retain Option nonempty check at caller.
    #[inline]pub(crate) fn first_key(self)->Option<Key>{
        if self.shape.h==0{return None}
        let r=i32::from(self.shape.r);Some(Key{x:self.x-r,y:self.y,z:self.z-r})
    }
'''
 s=rep(s,keys,new+keys)
# Only test-callable selector; no change to normal A.
s+='''\n#[cfg(first_key_oracle)]impl Frame{pub(crate) fn first_key_oracle(self)->Option<Key>{'''+('self.first_key()' if v=='F' else 'self.keys().next()')+'''}}\n'''
p.write_text(s)
p=out/'original.rs';s=p.read_text()
a='    pub fn owner_id(&self)->u64{self.session.entry(self.frame().keys().next().expect("nonempty")).expect("committed").owner_id}'
assert s.count(a)==1
if v=='F':
 s=rep(s,a,'    pub fn owner_id(&self)->u64{self.session.entry(self.frame().first_key().expect("nonempty")).expect("committed").owner_id}')
elif v=='P':
 s=rep(s,a,'''    pub fn owner_id(&self)->u64{
        crate::profile_authority::owner_begin();
        let key=self.frame().keys().next().expect("nonempty");
        crate::profile_authority::key_end();
        let id=self.session.entry(key).expect("committed").owner_id;
        crate::profile_authority::owner_end();id
    }''')
p.write_text(s)
if v=='P':
 p=out/'finite.rs';s=p.read_text()
 a=' pub fn horizon(&self)->Horizon{Horizon{owner:self.game.owner_id(),owner_epoch:self.game.epoch(),scene_revision:self.game.revision(),delta_revision:self.game.delta().expect("editable").revision(),generation:self.generation}}'
 s=rep(s,a,''' pub fn horizon(&self)->Horizon{
  crate::profile_authority::horizon_begin();
  let h=Horizon{owner:self.game.owner_id(),owner_epoch:self.game.epoch(),scene_revision:self.game.revision(),delta_revision:self.game.delta().expect("editable").revision(),generation:self.generation};
  crate::profile_authority::horizon_end();h
 }''');p.write_text(s)
for f in here.glob('*.rs'):shutil.copyfile(f,out/f.name)
