#!/usr/bin/env python3
"""Exact original controller baseline (no collision candidate). P profile; Z,N unused math studies."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
here=Path(__file__).resolve().parent;base=here.parent/'finite-body-slice-study'
pins={base/'results/SHA256SUMS':'e4b6d35f97e74114496a863d4805d19aa8917572260adbbdd6aef886eddbe6b6',
      base/'prepare.py':'32ad077e2fd3d1564a870c4aec9ad7810d513596026c81fadc5c02fa7324ee68'}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,str(p)
subprocess.run(['sha256sum','--status','-c','results/SHA256SUMS'],cwd=base,check=True)
out=Path(sys.argv[1]).resolve();v=sys.argv[2];assert v in ('A','P','Z','N') and len(sys.argv)==3
subprocess.run([sys.executable,str(base/'prepare.py'),str(out),'A'],check=True)
p=out/'controller.rs';s=p.read_text()
old='''        let dt=finite(dt).clamp(0.0,0.1);
        let mut s=finite(strafe).clamp(-1.0,1.0);
        let mut f=finite(forward).clamp(-1.0,1.0);
        let mag=(s*s+f*f).sqrt();
        if mag>1.0 {s/=mag; f/=mag;}
        let (sy,cy)=self.yaw.sin_cos();
        let vx=(cy*s+sy*f)*SPEED;
        let vz=(sy*s-cy*f)*SPEED;'''
assert s.count(old)==1
if v=='P':
 new='''        let dt=finite(dt).clamp(0.0,0.1);
        crate::profile_math::begin(dt);
        let mut s=finite(strafe).clamp(-1.0,1.0);
        let mut f=finite(forward).clamp(-1.0,1.0);
        let sum=s*s+f*f;
        let mag=sum.sqrt();
        crate::profile_math::classify(s,f,sum,mag,self.yaw);
        if mag>1.0 {s/=mag; f/=mag;}
        let (sy,cy)=self.yaw.sin_cos();
        let vx=(cy*s+sy*f)*SPEED;
        let vz=(sy*s-cy*f)*SPEED;
        crate::profile_math::end();'''
 s=s.replace(old,new)
elif v in ('Z','N'):
 new=(here/'zero.inc.rs').read_text()
 if v=='N':
  a='''            let mag=(s*s+f*f).sqrt();
            if mag>1.0 {s/=mag; f/=mag;}'''
  b='''            let sum=s*s+f*f;
            // Preserve original rounded sqrt>1 test at the boundary:
            // sum>1 may still round sqrt to exactly 1.
            if sum>1.0 {
                let mag=sum.sqrt();
                if mag>1.0 {s/=mag; f/=mag;}
            }'''
  assert new.count(a)==1;new=new.replace(a,b)
 s=s.replace(old,new.rstrip('\n'))
p.write_text(s)
for f in here.glob('*.rs'):
 if not f.name.endswith('.inc.rs'):shutil.copyfile(f,out/f.name)
