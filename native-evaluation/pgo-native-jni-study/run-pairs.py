#!/usr/bin/env python3
"""Actual profile-use A/B with new synthetic authored routes, no training run."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import csv,hashlib,os,statistics as st,subprocess,sys,tempfile
assert len(sys.argv)==5,'usage: run-pairs.py STABLE_PREP EXACT_025_HOST_PROOF CPU_A,CPU_B OUT'
root,old=map(lambda x:Path(x).resolve(),sys.argv[1:3]);pins=list(map(int,sys.argv[3].split(',')));out=Path(sys.argv[4]).resolve();h=Path(__file__).resolve().parent;assert len(pins)==2 and len(set(pins))==2 and set(pins)<=os.sched_getaffinity(0)and not out.is_relative_to(h.parents[1]);out.mkdir(mode=0o700)
evaldir=root/'eval-final';assert (evaldir/'libpgoeval.so').is_file();env=dict(os.environ,EGL_PLATFORM='surfaceless',LIBGL_ALWAYS_SOFTWARE='1',LP_NUM_THREADS='2',MESA_SHADER_CACHE_DISABLE='true');env.pop('LD_PRELOAD',None);env.pop('LLVM_PROFILE_FILE',None)
fields=['affinity','pair','order','arm','route','stage','index','primary_cpu_ns','primary_wall_ns','total_cpu_ns','total_wall_ns','pixel_sha256','work_sha256','save_sha256'];clocks=fields[7:11];identity=fields[4:7]+fields[11:]
legacy=[('cold',1),('look',20),('place',1),('remove',1)];finite=[('open',1),('cold',1),('controls',20),('before-craft',1),('crafted',1),('placed',1),('save',1),('far-shift',1),('far',1),('far-look',1),('reopen',1),('reopen-frame',1)]
expected=[(route,stage,i)for route,stages in [('legacy-float',legacy),('legacy-packed',legacy),('finite-cache',finite),('finite-diagnostic',finite)]for stage,n in stages for i in range(n)];assert len(expected)==108

def run_pin(a):
 raw=out/f'cpu{a}.csv';rows=[];proof=None
 with raw.open('x')as f:csv.DictWriter(f,fieldnames=fields).writeheader()
 for i in range(4):
  order='AB'if i%2==0 else 'BA'
  for arm in order:
   with tempfile.TemporaryDirectory(dir=out,prefix='private.')as tmp:
    cmd=['taskset','-c',str(a),'java','-Xcheck:jni','-ea','-Xms96m','-Xmx160m',f'-Djava.library.path={root/arm}:{evaldir}:{old/"old100"}','-cp',f'{evaldir/"classes"}:{old/"old100/classes"}','io.opencore.voxelpreview.PgoHeldout',tmp]
    r=subprocess.run(cmd,check=True,capture_output=True,text=True,env=env,timeout=180);assert 'PASS distinct held-out authored' in r.stderr
    lines=[l.split(',')for l in r.stdout.splitlines()if l.startswith('SAMPLE,')];assert len(lines)==108 and all(len(l)==11 for l in lines);batch=[]
    for l,(route,stage,s)in zip(lines,expected):
     assert l[1:4]==[route,stage,str(s)];n=list(map(int,l[4:8]));assert all(x>0 for x in n)and n[2]>=n[0]and n[3]>=n[1]
     event=stage in ('open','save','far-shift','reopen');assert (l[8]=='none')==event
     for z in l[9:] if event else l[8:]:assert len(z)==64 and set(z)<=set('0123456789abcdef')
     batch.append(dict(zip(fields,[a,i,order,arm,route,stage,s,*n,*l[8:]])))
    q=[tuple(x[k]for k in identity)for x in batch];assert proof is None or proof==q;proof=q;rows.extend(batch)
    with raw.open('a')as f:csv.DictWriter(f,fieldnames=fields).writerows(batch)
    print(a,i,arm,'108 held-out exact rows',flush=True)
 return rows,proof
with ThreadPoolExecutor(max_workers=2)as pool:done=list(pool.map(run_pin,pins))
assert done[0][1]==done[1][1];rows=[v for batch,_ in done for v in batch];assert len(rows)==1728
with (out/'samples.csv').open('x')as f:w=csv.DictWriter(f,fieldnames=fields);w.writeheader();w.writerows(rows)
result=[]
for a in pins:
 for route,stages in [('legacy-float',legacy),('legacy-packed',legacy),('finite-cache',finite),('finite-diagnostic',finite)]:
  for stage,n in stages+[('sum_measured',0)]:
   for clock in clocks:
    for stat in (['sum']if n==0 else ['median','p95','p99']if n>1 else ['single']):
     def value(i,arm):
      vals=[r[clock]for r in rows if (r['affinity'],r['pair'],r['arm'],r['route'])==(a,i,arm,route)and(stage=='sum_measured'or r['stage']==stage)];assert vals
      return sum(vals)if stat=='sum'else st.median(vals)if stat=='median'else sorted(vals)[(int(stat[1:])*len(vals)+99)//100-1]if stat.startswith('p')else vals[0]
     x=[value(i,'A')for i in range(4)];y=[value(i,'B')for i in range(4)];d=[100*(b/a-1)for a,b in zip(x,y)];result.append(dict(affinity=a,route=route,stage=stage,clock=clock,stat=stat,a_median_ns=st.median(x),b_median_ns=st.median(y),median_paired_pct=st.median(d),worst_paired_pct=max(d),wins=sum(b<a for a,b in zip(x,y)),ties=sum(a==b for a,b in zip(x,y))))
with (out/'summary.csv').open('x')as f:w=csv.DictWriter(f,fieldnames=list(result[0]));w.writeheader();w.writerows(result)
print('PASS held-out exact',len(rows),'rows/16 fresh JVMs/8 AB+BA pairs/summary',len(result),'with exact cross-affinity identity')
