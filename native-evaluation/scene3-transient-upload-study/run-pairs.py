#!/usr/bin/env python3
"""Paired fresh actual host F256 draws/accepted swaps, identical geometry."""
from pathlib import Path
import csv,os,statistics,subprocess,sys,tempfile
from concurrent.futures import ThreadPoolExecutor
if len(sys.argv)!=5:raise SystemExit('usage: run-pairs.py EXACT_025_HOST_PROOF CANDIDATE_HOST CPU_A,CPU_B OUT')
h=Path(__file__).resolve().parent;old=Path(sys.argv[1]).resolve();cand=Path(sys.argv[2]).resolve();pins=list(map(int,sys.argv[3].split(',')));out=Path(sys.argv[4]).resolve();assert len(pins)==2 and pins[0]!=pins[1] and set(pins)<=os.sched_getaffinity(0) and not out.is_relative_to(h.parents[1])
out.mkdir(parents=True,exist_ok=False,mode=0o700);classes=out/'classes';classes.mkdir()
subprocess.run([os.environ['JAVAC'],'-encoding','UTF-8','-cp',str(old/'old100/classes'),'-d',str(classes),str(h/'BenchActualFinite.java')],check=True)
env=dict(os.environ,EGL_PLATFORM='surfaceless',LIBGL_ALWAYS_SOFTWARE='1',LP_NUM_THREADS='2',MESA_SHADER_CACHE_DISABLE='true');env.pop('LD_PRELOAD',None)
fields=['affinity','profile','work','pair','order','variant','sample','draw_cpu_ns','draw_wall_ns','present_cpu_ns','present_wall_ns','total_cpu_ns','total_wall_ns','mode','sections','draws','hits','rebuilds','pixel_sha256','state_sha256']
clocks=fields[7:13]
PAIRS=4 # Balanced two AB/two BA on each affinity.
def run_pin(cpu):
 rows=[]
 raw=out/f'samples-{cpu}.csv'
 with raw.open('x')as f:csv.DictWriter(f,fieldnames=fields).writeheader()
 for p in (0,1):
  for work in ('steady','look'):
   for pair in range(PAIRS):
    order=('A','B') if pair%2==0 else ('B','A');proof=None
    for variant in order:
     libs=(old/'separate' if variant=='A'else cand)
     with tempfile.TemporaryDirectory(prefix='private.',dir=out)as tmp:
      cmd=['taskset','-c',str(cpu),'java','-Xcheck:jni','-ea','-Xms96m','-Xmx160m',f'-Djava.library.path={libs}:{old/"old100"}','-cp',f'{classes}:{old/"old100/classes"}','io.opencore.voxelpreview.BenchActualFinite',str(p),work,tmp]
      r=subprocess.run(cmd,env=env,check=True,capture_output=True,text=True,timeout=120)
      found=[l.split(',') for l in r.stdout.splitlines()if l.startswith('SAMPLE,')]
      assert len(found)==32 and all(len(x)==17 for x in found)
      group=[]
      for i,x in enumerate(found):
       assert x[1:4]==[str(p),work,str(i)]
       vals=list(map(int,x[4:15]));assert all(v>0 for v in vals[:6]) and vals[6]==(1 if p==0 else 2)and vals[7]==18 and vals[8]==18 and vals[9]>=0 and vals[10]>=0
       assert len(x[15])==64 and len(x[16])==64 and all(c in '0123456789abcdef' for c in x[15]+x[16])
       # Last two fields are exact pixel/state digests, not timings.
       group.append(dict(zip(fields,[cpu,p,work,pair,'AB'if pair%2==0 else 'BA',variant,i,*vals[:11],x[-2],x[-1]])))
      curr=[tuple(v[k]for k in ('mode','sections','draws','hits','rebuilds','pixel_sha256','state_sha256'))for v in group]
      assert proof is None or proof==curr;proof=curr
      rows.extend(group)
      with raw.open('a')as f:csv.DictWriter(f,fieldnames=fields).writerows(group)
      print(cpu,p,work,pair,variant,'exact',len(group),flush=True)
 return rows
# Separate affinity workers, one JVM at a time on each. Distinct concurrent pin
# runs share host resources, so retain noisy tails and do not infer phone gains.
with ThreadPoolExecutor(max_workers=2) as pool:rows=[r for batch in pool.map(run_pin,pins)for r in batch]
with (out/'samples.csv').open('x')as f:
 w=csv.DictWriter(f,fieldnames=fields);w.writeheader();w.writerows(rows)
# Pair medians and nearest-rank tails per actual 32-frame run.
def pct(xs,q):return sorted(xs)[(q*len(xs)+99)//100-1]
summary=[]
for cpu in pins:
 for p in (0,1):
  for w in ('steady','look'):
   subset=[r for r in rows if (r['affinity'],r['profile'],r['work'])==(cpu,p,w)]
   for clock in clocks:
    for stat,fn in [('median',statistics.median),('p95',lambda x:pct(x,95)),('p99',lambda x:pct(x,99))]:
     a=[fn([r[clock]for r in subset if r['pair']==i and r['variant']=='A'])for i in range(PAIRS)]
     b=[fn([r[clock]for r in subset if r['pair']==i and r['variant']=='B'])for i in range(PAIRS)]
     changes=[100*(y/x-1)for x,y in zip(a,b)]
     summary.append(dict(affinity=cpu,profile=p,work=w,clock=clock,stat=stat,a_median_ns=statistics.median(a),b_median_ns=statistics.median(b),median_paired_pct=statistics.median(changes),worst_paired_pct=max(changes),wins=sum(y<x for x,y in zip(a,b)),ties=sum(x==y for x,y in zip(a,b))))
with (out/'summary.csv').open('w')as f:
 w=csv.DictWriter(f,fieldnames=list(summary[0]));w.writeheader();w.writerows(summary)
print('PASS',len(rows),'exact actual paired frame samples')
