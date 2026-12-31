#!/usr/bin/env python3
"""Exact pinned coherent C/D + isolated endpoint guard E. No production."""
from pathlib import Path
import hashlib,subprocess,sys,shutil
here=Path(__file__).resolve().parent;prev=here.parent/'mcc1-coherent-cells-study'
pins={prev/'prepare.py':'5cef6578bdf87f8ebd680636a14a3d5e6ff6e97d242e40614447deb044b6fa09',prev/'coherent.inc.rs':'932cdee116b9524f56804a46644f30bd588f8a6e455cb9ebf2e9c333cf9d3065',prev/'bench.rs':'cc69bbe135cf4e035507d8b173a5ea25348e42419946220cad493113ce3cbcb7'}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,str(p)
out=Path(sys.argv[1]).resolve();v=sys.argv[2];assert v in ('C','D','E')
mode=sys.argv[3] if len(sys.argv)==4 else '';assert mode in ('','--wire-oracle')
subprocess.run([sys.executable,str(prev/'prepare.py'),str(out),'D' if v=='E' else v,*([mode]if mode else [])],check=True)
if v=='E':
 p=out/'candidate_codec.rs';s=p.read_text()
 old='            if block.iter().fold(0u16,|acc,&v|acc|(v^first))==0{'
 new='''            // Unequal endpoints prove not all lanes are equal. The
            // converse is insufficient: require the entire exact proof.
            if first==block[15]&&block.iter().fold(0u16,|acc,&v|acc|(v^first))==0{'''
 assert s.count(old)==1;p.write_text(s.replace(old,new))
for f in here.glob('*.rs'):shutil.copyfile(f,out/f.name)
