#!/usr/bin/env python3
"""Exact pinned C codec baseline; independent coherent block validation D."""
from pathlib import Path
import hashlib,subprocess,sys,shutil
here=Path(__file__).resolve().parent;prev=here.parent/'mcc1-checked-admission-study'
pins={prev/'prepare.py':'d737bf6bd8ba85cd887cd731faa061c018ea62c06c8b6193011d3fb0f44b0ace',prev/'histogram.inc.rs':'f4004fbcba1b055663e4c170f3082b6667228bd8001168cdf760981fd3086d46',prev/'lanes.inc.rs':'70a7af6ac8e1278c19632a64d6b8a40d234d5b2b242cad4bb24c2c7a6483e045'}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,str(p)
out=Path(sys.argv[1]).resolve();v=sys.argv[2];assert v in ('C','D')
mode=sys.argv[3] if len(sys.argv)==4 else '';assert mode in ('','--wire-oracle','--profile')
subprocess.run([sys.executable,str(prev/'prepare.py'),str(out),'C',*(['--wire-oracle'] if mode=='--wire-oracle' else [])],check=True)
def rep(s,a,b):
 assert s.count(a)==1,a[:80]
 return s.replace(a,b)
p=out/'candidate_codec.rs';s=p.read_text();(out/'coherent_baseline.rs').write_text(s)
old='''        for &raw in cells{
            if reg.from_raw(raw).is_none(){return Err(Error::UnknownCode)}
            count+=usize::from(insert(&mut seen,raw));
        }'''
if v=='D':s=rep(s,old,(here/'coherent.inc.rs').read_text())
if mode=='--profile':
 # Non-overlapping instrumented CPU/wall components in actual C/D encode,
 # parse and hot decode. All validation and owner logic unchanged.
 s=rep(s,'        if !origin_ok(origin){return Err(Error::Origin)}\n        let mut seen=[0u64;WORDS];let mut count=0;','        if !origin_ok(origin){return Err(Error::Origin)}\n        let mark=crate::prof::now();let mut seen=[0u64;WORDS];let mut count=0;')
 s=rep(s,'        let w=mode(count);let n=if w==16{0}else{count};','        crate::prof::add(0,mark);let mark=crate::prof::now();let w=mode(count);let n=if w==16{0}else{count};')
 s=rep(s,'        let dom=dominant(w,&b[HEADER+2*n..]);','        crate::prof::add(1,mark);let mark=crate::prof::now();let dom=dominant(w,&b[HEADER+2*n..]);')
 s=rep(s,'        let crc=crc32(&b);b.extend_from_slice(&crc.to_le_bytes());','        crate::prof::add(2,mark);let mark=crate::prof::now();let crc=crc32(&b);b.extend_from_slice(&crc.to_le_bytes());crate::prof::add(3,mark);')
 s=rep(s,"    pub(crate) fn parse(reg:&Registry,b:&'a [u8])->R<Self>{\n","    pub(crate) fn parse(reg:&Registry,b:&'a [u8])->R<Self>{\n        let mark=crate::prof::now();\n")
 s=rep(s,'        if crc32(&b[..end])!=u32::from_le_bytes(b[end..].try_into().unwrap()){return Err(Error::Checksum)}','        crate::prof::add(4,mark);let mark=crate::prof::now();if crc32(&b[..end])!=u32::from_le_bytes(b[end..].try_into().unwrap()){return Err(Error::Checksum)}crate::prof::add(5,mark);let mark=crate::prof::now();')
 s=rep(s,'                return Ok(Self{bytes:b,dominant:dominant_counts(w,data,&counts)})','                let dom=dominant_counts(w,data,&counts);crate::prof::add(6,mark);return Ok(Self{bytes:b,dominant:dom})')
 s=rep(s,'        Ok(Self{bytes:b,dominant:None})','        crate::prof::add(6,mark);Ok(Self{bytes:b,dominant:None})')
 o=out/'owner.rs';t=o.read_text()
 t=rep(t,'    let mut values=Vec::new();values.try_reserve_exact(HOT_CELLS)', '    let mark=crate::prof::now();let mut values=Vec::new();values.try_reserve_exact(HOT_CELLS)')
 t=rep(t,'    cold.decode_into(reg,&mut cells,DecodePath::Adaptive)?;Ok(OwnedHot{key,cells})','    crate::prof::add(7,mark);let mark=crate::prof::now();cold.decode_into(reg,&mut cells,DecodePath::Adaptive)?;crate::prof::add(8,mark);Ok(OwnedHot{key,cells})')
 o.write_text(t)
 q=out/'original.rs';t=q.read_text();t=rep(t,'        for(i,v)in out.iter_mut().enumerate(){*v=self.raw(k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32)}','        let mark=crate::prof::now();for(i,v)in out.iter_mut().enumerate(){*v=self.raw(k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32)}crate::prof::add(9,mark);')
 q.write_text(t)
p.write_text(s)
for f in here.glob('*.rs'):
 if not f.name.endswith('.inc.rs'):shutil.copyfile(f,out/f.name)
