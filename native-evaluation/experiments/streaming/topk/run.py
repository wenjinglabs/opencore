#!/usr/bin/env python3
"""Verify source/patch, compare the exact selection helper with full-order oracle; Linux CPU benchmark."""
import argparse,csv,hashlib,json,os,platform,shutil,statistics as st,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PIN={'streaming.rs':'313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48','bounded.rs':'779673438578d5f4e21a0e69fa67054dee8af33cf9b2af22986d9cb487663d71','LICENSE':'b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df','THIRD_PARTY_NOTICES.md':'7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a'}
NEXT={'streaming.rs':'1ec816a41bfc229e497633cb4558a54470b72a74af76c3c2dd95630cb69906c8','bounded.rs':'92e4bd9d3588b7abb254a900621375bf725b4e06c668f5cdd4fd506ca1c5b1ed'}
def verify(p,h):
 if hashlib.sha256(p.read_bytes()).hexdigest()!=h:raise RuntimeError('unexpected '+str(p))
a=argparse.ArgumentParser();a.add_argument('inputs',type=Path);a.add_argument('--output',type=Path,required=True);a.add_argument('--rustc',default='rustc');a.add_argument('--cpu',type=int);a.add_argument('--pairs',type=int,default=13);a.add_argument('--android-object',action='store_true');args=a.parse_args()
assert args.pairs>0
for name,sha in PIN.items():verify(args.inputs/name,sha)
verify(HERE/'topk.patch','3764eceedcae027aeec810359d70c79de3045b46b9d851f1164de53ea59be457')
if args.cpu is not None:os.sched_setaffinity(0,{args.cpu})
output=args.output;output.mkdir(parents=True,exist_ok=True)
if any(output.iterdir()):raise RuntimeError('Use empty output directory')
with tempfile.TemporaryDirectory() as t:
 root=Path(t);patch=root/'crates/horizon-client-render/src';(patch/'streaming').mkdir(parents=True)
 shutil.copyfile(args.inputs/'streaming.rs',patch/'streaming.rs');shutil.copyfile(args.inputs/'bounded.rs',patch/'streaming/bounded.rs')
 subprocess.run(['patch','--batch','--forward','--fuzz=0','-s','-p1','-i',str(HERE/'topk.patch')],cwd=root,check=True)
 verify(patch/'streaming.rs',NEXT['streaming.rs']);verify(patch/'streaming/bounded.rs',NEXT['bounded.rs'])
 for v,b in [('base', args.inputs/'bounded.rs'),('candidate',patch/'streaming/bounded.rs')]:
  shutil.copyfile(b,root/'bounded.rs');shutil.copyfile(HERE/'probe.rs',root/'probe.rs')
  cmd=[args.rustc,'--edition=2024','-C','opt-level=3',str(root/'probe.rs')]+(['--cfg','candidate'] if v=='candidate' else [])
  subprocess.run(cmd+['-o',str(root/v)],check=True)
  subprocess.run(cmd+['--test','-o',str(root/'tests')],check=True)
  with (output/(v+'-tests.txt')).open('w') as f:subprocess.run([str(root/'tests')],check=True,stdout=f)
  q=subprocess.check_output([str(root/v),'qa'],text=True).strip()
  if v=='base':q0=q
  else:assert q==q0
  print(v,q)
  if args.android_object:
   obj=root/(v+'.o');subprocess.run(cmd+['--target','aarch64-linux-android','--emit=obj','-o',str(obj)],check=True)
   h=obj.read_bytes();assert h[:6]==b'\x7fELF\x02\x01' and int.from_bytes(h[16:18],'little')==1 and int.from_bytes(h[18:20],'little')==183
   print(v,'AArch64 Android mock object OK')
 (output/'qa.txt').write_text(q+'\n')
 allrows=[];stats={};digests={}
 for i in range(args.pairs):
  for v in (('base','candidate') if not i%2 else ('candidate','base')):
   for s in subprocess.check_output([str(root/v)],text=True).splitlines():
    name,n,k,rep,t,cap,capB,d=s.split(',');n,k,rep,t,cap,capB=map(int,(n,k,rep,t,cap,capB))
    key=(name,n,k)
    assert digests.setdefault(key,d)==d
    stats.setdefault(key,{}).setdefault(v,[]).append((t,capB))
    allrows.append((i,v,name,n,k,rep,t,cap,capB,d))
 with (output/'paired.csv').open('w') as f:
  w=csv.writer(f,lineterminator='\n');w.writerow(['pair','version','case','rows','room','iterations','thread_cpu_ns','retained_capacity','capacity_bytes','digest']);w.writerows(allrows)
 summary={}
 for key,vs in stats.items():
  a,b=vs['base'],vs['candidate'];delta=[100*(y[0]/x[0]-1) for x,y in zip(a,b)]
  summary[str(key)]=dict(base_bytes=a[0][1],candidate_bytes=b[0][1],median_paired_cpu_pct=round(st.median(delta),2),candidate_faster=sum(x<0 for x in delta),pairs=len(delta))
 print(summary);(output/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
 (output/'environment.txt').write_text(platform.platform()+'\n'+subprocess.check_output([args.rustc,'-Vv'],text=True)+f'CPU affinity={sorted(os.sched_getaffinity(0))}, opt-level=3, CLOCK_THREAD_CPUTIME_ID\n')
