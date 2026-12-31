#!/usr/bin/env python3
"""Paired AB/BA actual read-only CPU replay, no renderer draw timing."""
from pathlib import Path
import csv,subprocess,os,sys,statistics as st,hashlib
if len(sys.argv)!=4:raise SystemExit('usage: bench-readonly.py OLD_BINARY COMMON_BINARY OUT')
a,b,p=Path(sys.argv[1]),Path(sys.argv[2]),Path(sys.argv[3]);p.mkdir(parents=True,exist_ok=True)
fields=['mode','operations','digest','thread_cpu_ns','wall_ns','session_inline','window_inline','owner_current_bytes','owner_peak_bytes','resident_bytes','staged_bytes','metadata_bytes','scene_revision']
def run(path,mode,cpu):
 cmd=['taskset','-c',str(cpu),str(path.resolve()),mode]
 raw=subprocess.check_output(cmd,text=True).strip().split(',')
 assert len(raw)==len(fields),raw
 d=dict(zip(fields,raw));assert d['mode']==mode
 for k in fields[1:]:
  if k!='digest':d[k]=int(d[k])
 return d
cpus=sorted(os.sched_getaffinity(0));assert cpus
selected=[x for x in (5,8) if x in cpus]
if len(selected)<2:selected=cpus[:min(2,len(cpus))]
if os.environ.get('BENCH_CPUS'):
 selected=[int(x)for x in os.environ['BENCH_CPUS'].split(',')];assert len(set(selected))==len(selected) and all(x in cpus for x in selected)
pairs=int(os.environ.get('BENCH_PAIRS','10'));assert 4<=pairs<=24 and pairs%2==0
oracle=[]
for path in [a,b]:oracle.append(run(path,'oracle',selected[0]))
def equal(x,y):
 for k in ['operations','digest','owner_current_bytes','owner_peak_bytes','resident_bytes','staged_bytes','metadata_bytes','scene_revision']:assert x[k]==y[k],(k,x,y)
equal(*oracle);print('ORACLE',oracle)
rows=[]
for cpu in selected:
 for mode in ['hot','cold']:
  equal(run(a,mode,cpu),run(b,mode,cpu))
  for i in range(pairs):
   order=[('A',a),('B',b)] if i%2==0 else [('B',b),('A',a)]
   ds={}
   for label,path in order:
    d=run(path,mode,cpu);ds[label]=d;rows.append(dict(cpu=cpu,pair=i,order='AB' if i%2==0 else 'BA',label=label,**d))
   equal(ds['A'],ds['B'])
with (p/'raw.csv').open('w') as f:
 w=csv.DictWriter(f,fieldnames=['cpu','pair','order','label']+fields);w.writeheader();w.writerows(rows)
with (p/'oracle.csv').open('w') as f:
 w=csv.DictWriter(f,fieldnames=['label']+fields);w.writeheader();w.writerows([dict(label=x,**d)for x,d in zip(['A','B'],oracle)])
def q90(xs):return sorted(xs)[max(0,(9*len(xs)+9)//10-1)]
summary=[]
for cpu in selected:
 for mode in ['hot','cold']:
  g=[r for r in rows if r['cpu']==cpu and r['mode']==mode];aa=[r for r in g if r['label']=='A'];bb=[r for r in g if r['label']=='B'];aa.sort(key=lambda r:r['pair']);bb.sort(key=lambda r:r['pair'])
  x=[b['thread_cpu_ns']/a['thread_cpu_ns'] for a,b in zip(aa,bb)];w=[b['wall_ns']/a['wall_ns']for a,b in zip(aa,bb)]
  result=dict(cpu=cpu,mode=mode,pairs=len(x),A_median_cpu_ns=st.median([r['thread_cpu_ns'] for r in aa]),B_median_cpu_ns=st.median([r['thread_cpu_ns'] for r in bb]),paired_cpu_median_ratio=st.median(x),paired_cpu_p90_ratio=q90(x),paired_wall_median_ratio=st.median(w),paired_wall_p90_ratio=q90(w),B_cpu_wins=sum(v<1 for v in x));summary.append(result);print(result)
with (p/'summary.csv').open('w')as f:w=csv.DictWriter(f,fieldnames=list(summary[0]));w.writeheader();w.writerows(summary)
print('PASS',len(rows)//2,'paired AB/BA actual OriginalSession read-only CPU workloads, exact digest/pose/owner logical caps; no phone performance')
