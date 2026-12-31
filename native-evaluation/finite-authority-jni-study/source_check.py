#!/usr/bin/env python3
from pathlib import Path
import sys,re,hashlib
r=Path(sys.argv[1]);a=r/'A/generated';f=r/'F/generated'
aa={p.relative_to(a)for p in a.rglob('*')if p.is_file()};ff={p.relative_to(f)for p in f.rglob('*')if p.is_file()};assert aa==ff
def normalized(p,root):
 b=p.read_bytes()
 if p.suffix!='.rs':return b
 # Generated module paths only (not arbitrary string replacement).
 prefix=str(root).encode()+b'/'
 return re.sub(rb'(?<=#\[path=")'+re.escape(prefix),b'$GENERATED/',b)
new='''    /// Exact first of x-outer/y-middle/z-inner Frame::keys on
    /// checked Frame/Shape. Retain Option nonempty check at caller.
    #[inline]pub(crate) fn first_key(self)->Option<Key>{
        if self.shape.h==0{return None}
        let r=i32::from(self.shape.r);Some(Key{x:self.x-r,y:self.y,z:self.z-r})
    }
'''.encode()
for p in sorted(aa):
 x=normalized(a/p,a);y=normalized(f/p,f)
 if str(p)=='owner.rs':assert y.count(new)==1;y=y.replace(new,b'')
 if str(p)=='original.rs':
  z=b'self.frame().first_key().expect("nonempty")';assert y.count(z)==1;y=y.replace(z,b'self.frame().keys().next().expect("nonempty")')
 assert x==y,str(p)
print(f'PASS {len(aa)} generated selected F256 leaves; only exact first-key helper and owner retrieval changed, expected generated absolute module paths normalized; current entry lookup and JNI/bridge/storage/decoder unchanged')
for n in ('jni.c','bridge.rs','facade.rs','finite.rs','pair_durable.rs','controller.rs','tests/FiniteScene3DPreview.java','tests/FiniteScene3DInfo.java'):print(n,hashlib.sha256((a/n).read_bytes()).hexdigest())
