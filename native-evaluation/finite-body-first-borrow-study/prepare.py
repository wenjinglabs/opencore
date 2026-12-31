#!/usr/bin/env python3
"""Pinned frozen A/B/C and D studies; independent E first-borrow narrow Y."""
from pathlib import Path
import hashlib,sys,subprocess
here=Path(__file__).resolve().parent;base=here.parent/'finite-body-slice-study';prior=here.parent/'finite-body-y-seam-study'
pins={base/'results/SHA256SUMS':'e4b6d35f97e74114496a863d4805d19aa8917572260adbbdd6aef886eddbe6b6',
      base/'prepare.py':'32ad077e2fd3d1564a870c4aec9ad7810d513596026c81fadc5c02fa7324ee68',
      prior/'results/SHA256SUMS':'f1739327be9b578461765930b8b016c81d1d10eaaf6ee32ca4c53cd94b4c72cb'}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,str(p)
for d in (base,prior):subprocess.run(['sha256sum','--status','-c','results/SHA256SUMS'],cwd=d,check=True)
out=Path(sys.argv[1]).resolve();v=sys.argv[2];assert v in ('A','E');count=len(sys.argv)==4 and sys.argv[3]=='--counts';assert len(sys.argv)==3 or count
args=[sys.executable,str(base/'prepare.py'),str(out),'A' if v=='A' else 'B']
if count and v=='A':args+=['--counts']
subprocess.run(args,check=True)
if v=='E':
 p=out/'session_scene.rs';s=p.read_text();old=(base/'body.inc.rs').read_text();new=(here/'body_first.inc.rs').read_text()
 assert s.count(old)==1
 if count:
  for key in ('Key{x:bx,y:by,z:bz}','Key{x:bx,y:by+1,z:bz}'):
   a=f'let Some(raw)=self.owner.committed_section_for_body({key})else{{return true}};'
   assert new.count(a)==1;new=new.replace(a,f'let slice=self.owner.committed_section_for_body({key});crate::counts::lookup(slice.is_some());let Some(raw)=slice else{{return true}};')
  for idx,n in [('lx+16*lz+256*ly',1),('lx+16*z+256*ly',1),('lx+16*z+256*y',1),('x+16*z+256*y',2)]:
   a=f'if raw[{idx}]!=self.policy.air{{return true}}'
   assert new.count(a)==n;new=new.replace(a,'crate::counts::raw();'+a)
  a='        match self.owner.committed_block_for_pose(x,y,z){Some(v)=>self.policy.classify(v),None=>CellKind::Barrier}'
  assert s.count(a)==1;s=s.replace(a,'''        let raw=self.owner.committed_block_for_pose(x,y,z);crate::counts::lookup(raw.is_some());if raw.is_some(){crate::counts::raw();}
        match raw{Some(v)=>self.policy.classify(v),None=>CellKind::Barrier}''')
 p.write_text(s.replace(old,new))
