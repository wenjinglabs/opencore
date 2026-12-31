#!/usr/bin/env python3
"""Pinned A/T/D/F composition (original, terrain B only, codec D only, both)."""
from pathlib import Path
import hashlib,subprocess,sys,shutil
here=Path(__file__).resolve().parent;root=here.parent
m=root/'mcc1-checked-admission-study';d=root/'mcc1-coherent-cells-study';t=root/'original-scene-terrain-fill-study'
pins={m/'prepare.py':'d737bf6bd8ba85cd887cd731faa061c018ea62c06c8b6193011d3fb0f44b0ace',d/'prepare.py':'5cef6578bdf87f8ebd680636a14a3d5e6ff6e97d242e40614447deb044b6fa09',d/'coherent.inc.rs':'932cdee116b9524f56804a46644f30bd588f8a6e455cb9ebf2e9c333cf9d3065',t/'columns.inc.rs':'a6c83c895b25690392345c1a0afa33bb4817c1281f45ea1b1d543ff176bd79b4'}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,str(p)
out=Path(sys.argv[1]).resolve();v=sys.argv[2];assert v in ('A','T','D','F');mode=sys.argv[3] if len(sys.argv)==4 else '';assert mode in ('','--wire-oracle','--pixel-oracle')
if v in ('A','T'):
 args=[sys.executable,str(m/'prepare.py'),str(out),'A']
else:
 args=[sys.executable,str(d/'prepare.py'),str(out),'D']
subprocess.run([*args,*(['--wire-oracle'] if mode=='--wire-oracle' else [])],check=True)
if v in ('T','F'):
 p=out/'original.rs';s=p.read_text()
 old='''    fn cells(self,k:Key,out:&mut [u16;HOT_CELLS]){
        for(i,v)in out.iter_mut().enumerate(){*v=self.raw(k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32)}
    }
'''
 assert s.count(old)==1;p.write_text(s.replace(old,(t/'columns.inc.rs').read_text()))
if mode=='--pixel-oracle':
 p=out/'service_check.rs';s=p.read_text()
 old=' for(x,y)in a.frames.iter().zip(&b.frames){same(x,y)}'
 new=''' for(x,y)in a.frames.iter().zip(&b.frames){same(x,y)}
 // Test-only complete actual color and D24 readback binary; no output
 // readback in ordinary timing. Caller-supplied scratch path only.
 {use std::io::Write;let mut out=std::fs::File::create(std::env::var("PIXEL_DUMP").expect("scratch dump path")).unwrap();
 for frame in a.frames.iter().chain(b.frames.iter()){out.write_all(&frame.color).unwrap();out.write_all(&frame.depth).unwrap();}}
'''
 assert s.count(old)==1;p.write_text(s.replace(old,new))
for f in here.glob('*.rs'):shutil.copyfile(f,out/f.name)
