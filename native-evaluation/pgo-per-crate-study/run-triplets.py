#!/usr/bin/env python3
"""Exact same new heldout routes, plain A / F256-only S / full PGO F."""
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction as F
import csv,os,statistics as st,subprocess,sys,tempfile
assert len(sys.argv)==5,'usage: run-triplets.py SELECTIVE_PROOF EXACT_025_HOST_PROOF CPU_A,CPU_B OUT'
root,old=map(lambda x:Path(x).resolve(),sys.argv[1:3]);pins=list(map(int,sys.argv[3].split(',')));out=Path(sys.argv[4]).resolve();h=Path(__file__).resolve().parent;assert len(pins)==2 and len(set(pins))==2 and set(pins)<=os.sched_getaffinity(0)and not out.is_relative_to(h.parents[1]);out.mkdir(mode=0o700)
evaldir=root/'eval';assert (evaldir/'libpgoeval.so').is_file();env=dict(os.environ,EGL_PLATFORM='surfaceless',LIBGL_ALWAYS_SOFTWARE='1',LP_NUM_THREADS='2',MESA_SHADER_CACHE_DISABLE='true');env.pop('LD_PRELOAD',None);env.pop('LLVM_PROFILE_FILE',None)
fields=['affinity','triplet','order','arm','route','stage','index','primary_cpu_ns','primary_wall_ns','total_cpu_ns','total_wall_ns','pixel_sha256','work_sha256','save_sha256'];clocks=fields[7:11];identity=fields[4:7]+fields[11:]
legacy=[('cold',1),('look',20),('place',1),('remove',1)];d224=[('open',1),('cold',1),('controls',20),('before-remove',1),('removed',1),('save',1),('reopen',1),('reopen-frame',1)];finite=[('open',1),('cold',1),('controls',20),('before-craft',1),('crafted',1),('placed',1),('save',1),('far-shift',1),('far',1),('far-look',1),('reopen',1),('reopen-frame',1)];routes=[('legacy-float',legacy),('legacy-packed',legacy),('editable-3d-old',d224),('finite-cache',finite),('finite-diagnostic',finite)]
expected=[(r,s,i)for r,ss in routes for s,n in ss for i in range(n)];assert len(expected)==135
orders=('ASF','FSA','SAF','FAS','AFS','SFA') # Every ordering exactly once on each pin.

def run_pin(a):
 raw=out/f'cpu{a}.csv';rows=[];proof=None
 with raw.open('x')as f:csv.DictWriter(f,fieldnames=fields).writeheader()
 for i,order in enumerate(orders):
  for arm in order:
   with tempfile.TemporaryDirectory(dir=out,prefix='private.')as tmp:
    cmd=['taskset','-c',str(a),'java','-Xcheck:jni','-ea','-Xms96m','-Xmx160m',f'-Djava.library.path={root/arm}:{evaldir}:{old/"old100"}','-cp',f'{evaldir/"classes"}:{old/"old100/classes"}','io.opencore.voxelpreview.SelectivePgoHeldout',tmp]
    r=subprocess.run(cmd,check=True,capture_output=True,text=True,env=env,timeout=240);assert 'PASS selective distinct held-out authored' in r.stderr
    lns=[l.split(',')for l in r.stdout.splitlines()if l.startswith('SAMPLE,')];assert len(lns)==135 and all(len(l)==11 for l in lns);batch=[]
    for l,(route,stage,s)in zip(lns,expected):
     assert l[1:4]==[route,stage,str(s)];v=list(map(int,l[4:8]));assert all(x>0 for x in v)and v[2]>=v[0]and v[3]>=v[1]
     ev=stage in ('open','save','far-shift','reopen');assert (l[8]=='none')==ev
     for z in l[9:]if ev else l[8:]:assert len(z)==64 and set(z)<=set('0123456789abcdef')
     batch.append(dict(zip(fields,[a,i,order,arm,route,stage,s,*v,*l[8:]])))
    q=[tuple(x[k]for k in identity)for x in batch];assert proof is None or proof==q;proof=q;rows.extend(batch)
    with raw.open('a')as f:csv.DictWriter(f,fieldnames=fields).writerows(batch)
    print(a,i,arm,'135 held-out exact rows',flush=True)
 return rows,proof
with ThreadPoolExecutor(max_workers=2)as pool:done=list(pool.map(run_pin,pins))
assert done[0][1]==done[1][1];rows=[v for batch,_ in done for v in batch];assert len(rows)==4860
with (out/'samples.csv').open('x')as f:w=csv.DictWriter(f,fieldnames=fields);w.writeheader();w.writerows(rows)
result=[]
for a in pins:
 for route,ss in routes:
  for stage,n in ss+[('sum_measured',0)]:
   for clock in clocks:
    for stat in (['sum']if n==0 else ['median','p95','p99']if n>1 else ['single']):
     def value(i,arm):
      v=sorted(r[clock]for r in rows if (r['affinity'],r['triplet'],r['arm'],r['route'])==(a,i,arm,route)and(stage=='sum_measured'or r['stage']==stage));assert v
      return sum(v)if stat=='sum'else st.median(v)if stat=='median'else v[(int(stat[1:])*len(v)+99)//100-1]if stat.startswith('p')else v[0]
     x=[value(i,'A')for i in range(6)]
     for arm in ('S','F'):
      y=[value(i,arm)for i in range(6)];d=[100*(F(b,a)-1)for a,b in zip(map(F,x),map(F,y))];result.append(dict(affinity=a,route=route,stage=stage,clock=clock,stat=stat,arm=arm,a_median_ns=st.median(x),other_median_ns=st.median(y),median_paired_pct=float(st.median(d)),worst_paired_pct=float(max(d)),wins=sum(b<a for a,b in zip(x,y)),ties=sum(a==b for a,b in zip(x,y))))
assert len(result)==880
with (out/'summary.csv').open('x')as f:w=csv.DictWriter(f,fieldnames=list(result[0]));w.writeheader();w.writerows(result)
print('PASS exact held-out',len(rows),'rows/36 fresh JVMs/12 balanced A/S/F triplets/880 summaries and cross-affinity identity')
