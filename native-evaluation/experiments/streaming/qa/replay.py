#!/usr/bin/env python3
"""Compare exact pinned scheduler source slices against an independent whole-sort + per-section oracle."""
from pathlib import Path
import subprocess,tempfile,hashlib,argparse
HERE=Path(__file__).resolve().parent
PINS=['313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48','29a14ac3f007d47158489a1f5a7afd9fcf5d6130df7804cb58eba1038d8fee31','29194a9bfb1d8e6cdea62f580bf149a1d7d1b8cd6065d10d308bf5e0e72e9e42','779673438578d5f4e21a0e69fa67054dee8af33cf9b2af22986d9cb487663d71','032ac5644e93255089b0a8ad5a78b2d4340b9b78d54a2807a21c5c0a498f9c4c']
def load(path,sha):
 b=path.read_bytes()
 if hashlib.sha256(b).hexdigest()!=sha:raise ValueError(f'unexpected source: {path}')
 return b.decode()
p=argparse.ArgumentParser(description=__doc__);p.add_argument('original',type=Path);p.add_argument('saturation',type=Path);p.add_argument('section_budget',type=Path);p.add_argument('bounded',type=Path);p.add_argument('section_mask',type=Path);p.add_argument('--rustc', default='rustc');p.add_argument('--topk',nargs=2,type=Path,metavar=('STREAM','BOUNDED'));p.add_argument('--soft',type=Path);a=p.parse_args()
orig,cpu,budget,bounded,mask=[load(x,s) for x,s in zip([a.original,a.saturation,a.section_budget,a.bounded,a.section_mask],PINS)]
with tempfile.TemporaryDirectory() as d:
 wd=Path(d);(wd/'section_mask.rs').write_text(mask);(wd/'bounded.rs').write_text(bounded)
 variants=[('original',orig,bounded),('saturation',cpu,bounded),('budget',budget,bounded)]
 if a.soft:variants.append(('soft',load(a.soft,'61bc73a0067a54b4584a76a9d60e0b5bffe9322862229d35998d68b665195170'),bounded))
 if a.topk:variants.append(('topk',load(a.topk[0],'1ec816a41bfc229e497633cb4558a54470b72a74af76c3c2dd95630cb69906c8'),load(a.topk[1],'92e4bd9d3588b7abb254a900621375bf725b4e06c668f5cdd4fd506ca1c5b1ed')))
 for name,src,bm in variants:
  (wd/'bounded.rs').write_text(bm)
  la=src.index('        // for again, from the current centre, as capacity frees.');la=src.index('\n',la)+1
  lb=src.index('        hz_laps.lap("st_light");',la)
  ma=src.index('        // sections, and columns waiting for light cost one look per frame.');ma=src.index('\n',ma)+1
  mb=src.index('        self.cover_current = false;',ma)
  code='#![allow(dead_code,unused_variables)]\nmod bounded;mod section_mask;use bounded::nearest_first;use section_mask::SectionMask;\n'+(HERE/'shim.rs').read_text()+'''
impl Engine{fn actual(&mut self,world:&mut World){
let(mut light,mut gone,mut columns,mut candidates)=(Vec::new(),Vec::new(),Vec::<(C,SectionMask)>::new(),Vec::new());let hz_laps=Laps;
'''+src[la:lb]+src[ma:mb]+'\n}}\n'+(HERE/'cases.rs').read_text()
  if name=='topk':code=code.replace('use bounded::nearest_first;','use bounded::{nearest_first,push_nearest};')
  (wd/'main.rs').write_text(code)
  subprocess.run([a.rustc,'--edition=2024','-Copt-level=2',str(wd/'main.rs'),'-o',str(wd/'probe')],check=True)
  print(name,flush=True);subprocess.run([str(wd/'probe'),name],check=True)

 if a.topk:
  (wd/'verify.rs').write_text((HERE/'topk_cases.rs').read_text())
  subprocess.run([a.rustc,'--edition=2024','-Copt-level=2',str(wd/'verify.rs'),'-o',str(wd/'verify')],check=True)
  subprocess.run([str(wd/'verify')],check=True)
