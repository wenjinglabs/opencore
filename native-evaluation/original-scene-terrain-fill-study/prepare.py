#!/usr/bin/env python3
"""Three exact synthetic original scene variants in fresh external scratch."""
from pathlib import Path
import hashlib,shutil,subprocess,sys
here=Path(__file__).resolve().parent;src=here.parent/'original-scene-service-3d'
pins={src/'original.rs':'c36ca8cebf8d2197cd57a5f37976d36837268647c9c564a0d4942e6bab43006f',src/'prepare.py':'b0f2b58bd33875b8ea172e24dc306f02862f8131d748d237e2a8aa30c44da814',src/'check.rs':'e49b31ab0d5f2ae48b98866e21ed13e6bb73ad118d0bc10c722ff4539da7bbb6'}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,str(p)
out=Path(sys.argv[1]).resolve();assert not out.exists(),"fresh nonexistent directory"
subprocess.run([sys.executable,str(src/'prepare.py'),str(out)],check=True)
source=(out/'original.rs').read_text()
old='''    fn cells(self,k:Key,out:&mut [u16;HOT_CELLS]){
        for(i,v)in out.iter_mut().enumerate(){*v=self.raw(k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32)}
    }
'''
assert source.count(old)==1
(out/'original_a.rs').write_text(source.replace(old,old.replace('    fn cells','    pub(crate) fn cells')))
for suffix,name in [('b','columns'),('c','planes')]:
    fragment=(here/(name+'.inc.rs')).read_text();assert fragment.startswith('// Original independent')
    (out/f'original_{suffix}.rs').write_text(source.replace(old,fragment))
# Only verifier builds with --cfg terrain_wire_oracle: capture actual
# canonical wires at the exact original budget owner call sites. No timing
# build hooks, no extra production allocation or access to private payloads.
if len(sys.argv)==3 and sys.argv[2]=='--wire-oracle':
    bp=out/'budget.rs';budget=bp.read_text()
    for old,new in [
     ('let x=ColdSection::encode(registry,self.fingerprint,owned_origin(self.tag.key),cells)?;',
      'let x=ColdSection::encode(registry,self.fingerprint,owned_origin(self.tag.key),cells)?;\n        #[cfg(terrain_wire_oracle)] terrain_wire_capture(self.tag.key,x.bytes());'),
     ('let input=ColdSection::encode(registry,registry.fingerprint(),owned_origin(key),&cells)?;',
      'let input=ColdSection::encode(registry,registry.fingerprint(),owned_origin(key),&cells)?;\n            #[cfg(terrain_wire_oracle)] terrain_wire_capture(key,input.bytes());')]:
        assert budget.count(old)==1
        budget=budget.replace(old,new)
    budget+="""
    #[cfg(terrain_wire_oracle)]
    std::thread_local!{static TERRAIN_WIRE:std::cell::RefCell<Vec<(Key,Vec<u8>)>>=const{std::cell::RefCell::new(Vec::new())};}
    #[cfg(terrain_wire_oracle)]
    fn terrain_wire_capture(k:Key,b:&[u8]){TERRAIN_WIRE.with(|v|v.borrow_mut().push((k,b.to_vec())));}
    #[cfg(terrain_wire_oracle)]
    pub fn take_terrain_wire_capture()->Vec<(Key,Vec<u8>)>{TERRAIN_WIRE.with(|v|std::mem::take(&mut *v.borrow_mut()))}
    """
    bp.write_text(budget)
# Candidate source is exactly original except changed private Terrain::cells and its three helpers.
for p in here.glob('*.rs'):
    if not p.name.endswith('.inc.rs'):shutil.copyfile(p,out/p.name)
