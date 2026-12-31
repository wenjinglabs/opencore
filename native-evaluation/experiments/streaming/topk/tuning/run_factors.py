#!/usr/bin/env python3
"""Exploratory buffer factors, isolated from the actual frozen V1 patch."""
from pathlib import Path
import argparse,hashlib,subprocess,shutil,tempfile,statistics,json,csv,os
p=argparse.ArgumentParser();p.add_argument('base',type=Path);p.add_argument('bounded',type=Path);p.add_argument('probe',type=Path);p.add_argument('out',type=Path);p.add_argument('--cpu',type=int);p.add_argument('--rustc',default='rustc');a=p.parse_args()
def check(f,h):
 data=f.read_bytes(); assert hashlib.sha256(data).hexdigest()==h;return data.decode()
b=check(a.base,'779673438578d5f4e21a0e69fa67054dee8af33cf9b2af22986d9cb487663d71')
c=check(a.bounded,'92e4bd9d3588b7abb254a900621375bf725b4e06c668f5cdd4fd506ca1c5b1ed')
if a.cpu is not None:os.sched_setaffinity(0,{a.cpu})
a.out.mkdir(exist_ok=True,parents=True)
res={};rows=[];digest={}
with tempfile.TemporaryDirectory() as t:
 t=Path(t);shutil.copyfile(a.probe,t/'probe.rs')
 for m in [0,2,4,8]:
  src=b if m==0 else c.replace('room.saturating_mul(2)','room.saturating_mul('+str(m)+')')
  (t/'bounded.rs').write_text(src)
  subprocess.run([a.rustc,'--edition=2024','-Copt-level=3',str(t/'probe.rs'),'-o',str(t/f'f{m}')]+(['--cfg','candidate'] if m else []),check=True)
  q=subprocess.check_output([str(t/f'f{m}'),'qa'],text=True)
  if m==0:w=q
  else:assert q==w
 for i in range(7):
  modes=[0,2,4,8] if i%2==0 else [8,4,2,0]
  for m in modes:
   for line in subprocess.check_output([str(t/f'f{m}')],text=True).splitlines():
    name,n,k,rep,ns,cap,b,d=line.split(',');key=(name,n.strip(),k); assert digest.setdefault(key,d)==d
    res.setdefault(key,{}).setdefault(m,[]).append((int(ns),int(b)))
    rows.append((i,m,name,n.strip(),k,rep,ns,cap,b,d))
with (a.out/'paired.csv').open('w') as f:
 wr=csv.writer(f,lineterminator='\n');wr.writerow('pair factor case rows room reps cpu_ns cap cap_bytes digest'.split());wr.writerows(rows)
s={}
for key,vals in res.items():
 base=vals[0];s[str(key)]={m:{'cpu_pct':round(statistics.median(100*(x[0]/y[0]-1) for x,y in zip(a,base)),2),'bytes':a[0][1]} for m,a in vals.items()}
(a.out/'summary.json').write_text(json.dumps(s,indent=2)+'\n');print(s)
