#!/usr/bin/env python3
"""Pinned frozen A/B/C study, independent D narrow Y seam; source-only."""
from pathlib import Path
import hashlib,sys,subprocess
here=Path(__file__).resolve().parent;base=here.parent/'finite-body-slice-study'
pins={base/'results/SHA256SUMS':'e4b6d35f97e74114496a863d4805d19aa8917572260adbbdd6aef886eddbe6b6',
      base/'prepare.py':'32ad077e2fd3d1564a870c4aec9ad7810d513596026c81fadc5c02fa7324ee68'}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,str(p)
# Check every frozen input including actual oracle, normal timing source.
subprocess.run(['sha256sum','--status','-c','results/SHA256SUMS'],cwd=base,check=True)
out=Path(sys.argv[1]).resolve();v=sys.argv[2];assert v in ('A','D');count=len(sys.argv)==4 and sys.argv[3]=='--counts';assert len(sys.argv)==3 or count
args=[sys.executable,str(base/'prepare.py'),str(out),'A' if v=='A' else 'B']
if count and v=='A':args+=['--counts']
subprocess.run(args,check=True)
if v=='D':
 p=out/'session_scene.rs';s=p.read_text();old=(base/'body.inc.rs').read_text();new=(here/'body_y.inc.rs').read_text()
 assert s.count(old)==1;s=s.replace(old,new)
 if count:
  a='        match self.owner.committed_block_for_pose(x,y,z){Some(v)=>self.policy.classify(v),None=>CellKind::Barrier}'
  assert s.count(a)==1;s=s.replace(a,'''        let raw=self.owner.committed_block_for_pose(x,y,z);crate::counts::lookup(raw.is_some());if raw.is_some(){crate::counts::raw();}
        match raw{Some(v)=>self.policy.classify(v),None=>CellKind::Barrier}''')
  a='let Some(raw)=self.owner.committed_section_for_body(k)else{return true};'
  assert s.count(a)==1;s=s.replace(a,'let slice=self.owner.committed_section_for_body(k);crate::counts::lookup(slice.is_some());let Some(raw)=slice else{return true};')
  a='if raw[x+16*z+256*y]!=self.policy.air{return true}'
  assert s.count(a)==1;s=s.replace(a,'crate::counts::raw();if raw[x+16*z+256*y]!=self.policy.air{return true}')
 p.write_text(s)
