#!/usr/bin/env python3
"""Verify a pinned streaming source, then compile exact baseline/candidate release methods."""
from pathlib import Path
import argparse,subprocess,tempfile,hashlib,os,statistics,csv,json,shutil
here=Path(__file__).resolve().parent
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('inputs',type=Path,help='directory with streaming.rs, LICENSE and THIRD_PARTY_NOTICES.md')
p.add_argument('--rustc',default='rustc');p.add_argument('--cpu',type=int)
p.add_argument('--pairs',type=int,default=7);p.add_argument('--output',type=Path,required=True)
p.add_argument('--android-object',action='store_true');a=p.parse_args()
assert a.pairs>0
def verify(path,h):
 b=path.read_bytes()
 if hashlib.sha256(b).hexdigest()!=h: raise RuntimeError(f'bad hash for {path}')
 return b.decode()
def function(s,name):
 start=s.index('fn '+name+'(');pos=start+len('fn '+name+'(')
 i=s.index('{',pos);d=1;j=i+1
 while d:
  if s[j]=='{':d+=1
  if s[j]=='}':d-=1
  j+=1
 return s[start:j]
def run(cmd):return subprocess.check_output(list(map(str,cmd)),text=True).strip()
base=verify(a.inputs/'streaming.rs','313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48')
verify(a.inputs/'LICENSE','b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df')
verify(a.inputs/'THIRD_PARTY_NOTICES.md','7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a')
patch=verify(here/'unload_retire.patch','8cf29918e2ac34f2a814871675cffcf7d60879175993ebe013402b34686a7379')
if a.cpu is not None:os.sched_setaffinity(0,{a.cpu})
a.output.mkdir(exist_ok=True,parents=True)
if any(a.output.iterdir()):raise RuntimeError('Use new or empty output dir')
with tempfile.TemporaryDirectory() as td:
 d=Path(td);q=d/'patched.rs';q.write_text(base)
 subprocess.run(['patch','--batch','--forward','--fuzz=0',str(q)],input=patch,text=True,check=True)
 new=verify(q,'c2b22ef4b6c72007536f3aadaf3344dc69dc70ebcfdfef45afa0e3b2cfb1d9cd')
 for v,s in [('base',base),('candidate',new)]:
  start=s.index('        let retired = if !gone.is_empty()' if v=='candidate' else '        if !gone.is_empty()',s.index('    pub fn forget_columns('))
  end=s.index('        for &(x, z) in gone {',start)
  queued=s[s.index('struct Queued {'):s.index('struct Shared {')]
  probe=(here/'probe.rs').read_text().replace('/* QUEUED */',queued).replace('/* RELEASE */',function(s,'release_columns')).replace('/* QUEUE_BLOCK */',s[start:end]).replace('/* UPSTREAM_TEST */','#[test]\n'+function(s,'a_released_column_keeps_no_queued_job'))
  path=d/(v+'.rs');path.write_text(probe)
  flags=[a.rustc,'--edition=2024','-A','warnings','-Copt-level=3',str(path)]+(['--cfg','candidate'] if v=='candidate' else [])
  exe=d/v;subprocess.run(flags+['-o',str(exe)],check=True)
  subprocess.run(flags+['--test','-o',str(d/'test')],check=True)
  print(v,run([d/'test']))
  qa=run([exe,'qa']);print(v,qa);(a.output/(v+'-qa.txt')).write_text(qa+'\n')
  if a.android_object:
   obj=d/(v+'.o');subprocess.run(flags+['--emit=obj','--target','aarch64-linux-android','-o',str(obj)],check=True)
   h=obj.read_bytes();assert h[:6]==b'\x7fELF\x02\x01' and int.from_bytes(h[16:18],'little')==1 and int.from_bytes(h[18:20],'little')==183
   print(v,'verified AArch64 Android relocatable object')
 rows=[]; samples={};checks={}
 for i in range(a.pairs):
  for v in (('base','candidate') if not i%2 else ('candidate','base')):
   for l in run([d/v]).splitlines():
    k,lock,total,lost,cap,aux,inline=l.split(','); ns=tuple(map(int,[lock,total,lost,cap,aux,inline]));rows.append([i,v,k,*ns]);samples[i,v,k]=ns
    assert checks.setdefault(k,lost)==lost
 with (a.output/'paired.csv').open('w') as f:
  w=csv.writer(f,lineterminator='\n');w.writerow(['pair','version','case','acquire_helper_unlock_thread_cpu_ns','total_through_drop_thread_cpu_ns','retired_total','final_heap_capacity_entries','candidate_auxiliary_entry_bytes_formula','mock_queued_size']);w.writerows(rows)
 fields={}
 for k in checks:
  fields[k]={}
  for pos,n in [(0,'lock_interval'),(1,'whole_retirement')]:
   ps=[100*(samples[i,'candidate',k][pos]/samples[i,'base',k][pos]-1) for i in range(a.pairs)]
   fields[k][n]={'median_paired_pct':round(statistics.median(ps),2),'candidate_faster':sum(x<0 for x in ps),'pairs':len(ps)}
 (a.output/'summary.json').write_text(json.dumps(fields,indent=2)+'\n');print(fields)
 (a.output/'environment.txt').write_text(run([a.rustc,'-Vv'])+'\naffinity='+str(sorted(os.sched_getaffinity(0)))+'\n')
