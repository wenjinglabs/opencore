#!/usr/bin/env python3
from pathlib import Path
import sys,hashlib
root=Path(sys.argv[1])
def text(v,f):return (root/v/f).read_text()
a=text('A','owner.rs');f=text('F','owner.rs')
new='''    /// Exact first of x-outer/y-middle/z-inner Frame::keys on
    /// checked Frame/Shape. Retain Option nonempty check at caller.
    #[inline]pub(crate) fn first_key(self)->Option<Key>{
        if self.shape.h==0{return None}
        let r=i32::from(self.shape.r);Some(Key{x:self.x-r,y:self.y,z:self.z-r})
    }
'''
assert f.count(new)==1
f=f.replace(new,'').replace('fn first_key_oracle(self)->Option<Key>{self.first_key()}','fn first_key_oracle(self)->Option<Key>{self.keys().next()}')
pa=f'#[path="{root/"A"/"budget.rs"}"]'
pf=f'#[path="{root/"F"/"budget.rs"}"]'
assert a.count(pa)==f.count(pf)==1
assert a==f.replace(pf,pa);print('owner.rs exact after only new first-key helper, cfg oracle selector and expected generated budget module path')
a=text('A','original.rs');f=text('F','original.rs')
assert f.count('self.frame().first_key().expect("nonempty")')==1
assert f.replace('self.frame().first_key().expect("nonempty")','self.frame().keys().next().expect("nonempty")')==a
print('original.rs exact after only first-key expression substitution; original exact committed entry expectation unchanged')
for n in ('controller.rs','finite.rs','session_scene.rs','budget.rs','generator.rs','delta.rs','prepared.rs','pair.rs','world.rs'):
 a=(root/'A'/n).read_bytes();f=(root/'F'/n).read_bytes();assert a==f,n
 print(n,hashlib.sha256(a).hexdigest())
