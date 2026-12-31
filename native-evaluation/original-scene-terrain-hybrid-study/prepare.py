#!/usr/bin/env python3
"""Exact A/B initial study + isolated D hybrid. Test/profile instrumentation optional."""
from pathlib import Path
import hashlib,subprocess,shutil,sys
here=Path(__file__).resolve().parent;base=here.parent/'original-scene-terrain-fill-study'
pins={base/'columns.inc.rs':'a6c83c895b25690392345c1a0afa33bb4817c1281f45ea1b1d543ff176bd79b4',base/'prepare.py':'3b06436ba62e2e1ef19e371c4a289d6582801dda478400e56c2dc079290fe511'}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,str(p)
out=Path(sys.argv[1]).resolve();assert not out.exists()
wire=len(sys.argv)==3 and sys.argv[2]=='--wire-oracle'
profile=len(sys.argv)==3 and sys.argv[2]=='--profile'
subprocess.run([sys.executable,str(base/'prepare.py'),str(out),*(['--wire-oracle'] if wire else [])],check=True)
source=(out/'original.rs').read_text()
old='''    fn cells(self,k:Key,out:&mut [u16;HOT_CELLS]){
        for(i,v)in out.iter_mut().enumerate(){*v=self.raw(k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32)}
    }
'''
assert source.count(old)==1
(out/'original_d.rs').write_text(source.replace(old,(here/'hybrid.inc.rs').read_text()))
for p in here.glob('*.rs'):
 if not p.name.endswith('.inc.rs'):shutil.copyfile(p,out/p.name)
if profile:
 # Separate instrumentation only; generated normal source/bench unaffected.
 p=out/'budget.rs';s=p.read_text()
 old='''            let mut cells=[0u16;HOT_CELLS];source(key,&mut cells);
            let input=ColdSection::encode(registry,registry.fingerprint(),owned_origin(key),&cells)?;
            let i=frame.shape.index(key);if hot[i].is_some(){return Err(BudgetError::Invariant)}
            hot[i]=Some(owned_decode(registry,key,input.bytes())?);'''
 new='''            let mut cells=[0u16;HOT_CELLS];let p0=crate::prof::now();source(key,&mut cells);let p1=crate::prof::now();
            let input=ColdSection::encode(registry,registry.fingerprint(),owned_origin(key),&cells)?;let p2=crate::prof::now();
            let i=frame.shape.index(key);if hot[i].is_some(){return Err(BudgetError::Invariant)}
            hot[i]=Some(owned_decode(registry,key,input.bytes())?);let p3=crate::prof::now();
            crate::prof::record("open",key,input.bytes().len(),input.width(),p0,p1,p2,p3);'''
 assert s.count(old)==1;p.write_text(s.replace(old,new))
 for m in ('a','b','d'):
  p=out/f'original_{m}.rs';s=p.read_text()
  old='''            let mut cells=[0;HOT_CELLS];self.terrain.cells(key,&mut cells);
            j.encode(self.registry,&cells)?;self.session.stage(&j)?;Ok(())'''
  new='''            let mut cells=[0;HOT_CELLS];let p0=crate::prof::now();self.terrain.cells(key,&mut cells);let p1=crate::prof::now();
            j.encode(self.registry,&cells)?;let p2=crate::prof::now();self.session.stage(&j)?;let p3=crate::prof::now();
            crate::prof::record("stage",key,j.actual_bytes(),0xff,p0,p1,p2,p3);Ok(())'''
  assert s.count(old)==1;p.write_text(s.replace(old,new))
