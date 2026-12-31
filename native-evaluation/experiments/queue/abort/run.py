#!/usr/bin/env python3
"""Build exact abort and queue comparison code from the pinned file against logical payloads."""
import argparse, csv, hashlib, json, os, statistics as st, subprocess, tempfile
from pathlib import Path
here=Path(__file__).resolve().parent
p=argparse.ArgumentParser(description=__doc__);p.add_argument('inputs',type=Path,help='Folder with streaming.rs, LICENSE, THIRD_PARTY_NOTICES.md')
p.add_argument('--output',type=Path,required=True);p.add_argument('--rustc',default='rustc');p.add_argument('--android-object',action='store_true');p.add_argument('--pairs',type=int,default=9);p.add_argument('--cpu',type=int)
a=p.parse_args()
def checked(path,sha):
 b=path.read_bytes(); assert hashlib.sha256(b).hexdigest()==sha,path;return b.decode()
s=checked(a.inputs/'streaming.rs','313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48')
checked(a.inputs/'LICENSE','b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df')
checked(a.inputs/'THIRD_PARTY_NOTICES.md','7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a')
patch=checked(here/'abort_retirement.patch','c1fbc52448c7825262743e008fbf7863be246799ad3da3c74d84626c00ada798')
if a.cpu is not None:os.sched_setaffinity(0,{a.cpu})
a.output.mkdir(exist_ok=True,parents=True)
assert not any(a.output.iterdir()),'use an empty output directory'
qs=s[s.index('struct Queued {'):s.index('struct Shared {')]
with tempfile.TemporaryDirectory() as t:
 d=Path(t);path=d/'candidate.rs';path.write_text(s);subprocess.run(['patch','--batch','--forward','--fuzz=0',str(path)],input=patch,text=True,check=True)
 c=checked(path,'8b3921c88f3e2c774c46fbdf70a6a4e20cfbf97de85ce4f78bc1c8c4c245a318')
 variants=['baseline','candidate'];bins={};result=[]
 for i,(label,src) in enumerate(zip(variants,(s,c))):
  method=src[src.index('    pub fn abort_generation(&mut self) {'):src.index('    /// Save what generation holds outside the world:')]
  rs=d/(label+'.rs');rs.write_text((here/'probe.rs').read_text().replace('// EXACT_QUEUED',qs).replace('// EXACT_ABORT',method))
  bins[label]=d/label
  cmd=[a.rustc,'--edition=2024','-Awarnings','-Copt-level=3',str(rs)]+(['--cfg','candidate'] if i else [])
  subprocess.run(cmd+['-o',str(bins[label])],check=True)
  r=subprocess.run([str(bins[label])],capture_output=True,text=True,check=True);result.append(label+'\n'+r.stdout)
  if a.android_object:
   ob=d/(label+'.o');subprocess.run(cmd+['--target','aarch64-linux-android','--emit=obj','-o',str(ob)],check=True)
   b=ob.read_bytes();assert b[:6]==b'\x7fELF\x02\x01' and int.from_bytes(b[16:18],'little')==1 and int.from_bytes(b[18:20],'little')==183
   result.append('AArch64 Android mock object verified\n')
 out=''.join(result);print(out,end='');(a.output/'checks.txt').write_text(out)
 rows=[];stats={}
 for pair in range(a.pairs):
  for label in variants[::(-1 if pair%2 else 1)]:
   for line in subprocess.check_output([str(bins[label]),'bench'],text=True).splitlines():
    n,*vals=line.split(',');v=list(map(int,vals));rows.append([pair,label,n]+v);stats[pair,label,n]=v
 with (a.output/'pairs.csv').open('w') as f:
  w=csv.writer(f,lineterminator='\n');w.writerow(['pair','variant','case','jobs','blocks_per_payload','repeats','abort_elapsed_ns_sum','queue_lock_held_ns_sum','saved_total']);w.writerows(rows)
 if a.pairs:
  summary={}
  for k in sorted(set(x[2] for x in rows)):
   pairs=[[stats[i,j,k] for j in variants] for i in range(a.pairs)]
   summary[k]={name:round(st.median([(b[idx]/a_[idx]-1)*100 for a_,b in pairs]),2) for name,idx in [('paired_elapsed_pct',3),('paired_held_pct',4)]}
  (a.output/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');print(summary)
 (a.output/'environment.txt').write_text(subprocess.check_output([a.rustc,'-Vv'],text=True)+'affinity='+str(sorted(os.sched_getaffinity(0)))+'\n')
