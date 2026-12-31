#!/usr/bin/env python3
"""Actual balanced isolated layout A/B; complete host workloads not frame P99."""
from pathlib import Path
import csv,os,sys,statistics as st,subprocess
p=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]);out.mkdir(parents=True,exist_ok=False)
selected=list(map(int,os.environ.get('BENCH_CPUS','5,7').split(',')));assert len(set(selected))==len(selected) and all(c in os.sched_getaffinity(0)for c in selected)
pairs=int(os.environ.get('BENCH_PAIRS','12'));assert 4<=pairs<=24 and pairs%2==0
fields=['mode','operations','digest','thread_cpu_ns','wall_ns','session_inline','window_inline','owner_current_bytes','owner_peak_bytes','resident_bytes','staged_bytes','metadata_bytes','scene_revision','delta_revision','delta_backing','changes']
modes=['hot','cold','edit-step','edit-ray','edit-cold','edit-open']
def run(label,mode,cpu):
 x=('read-' if mode in ['hot','cold'] else 'edit-')+('shared' if label=='A'else'compact')
 r=subprocess.check_output(['taskset','-c',str(cpu),str(p/x),mode],text=True).strip().split(',')
 if len(r)==13:r+=['0','0','0']
 assert len(r)==len(fields),(mode,r)
 d=dict(zip(fields,r));assert d['mode']==mode
 for k in fields[1:]:
  if k!='digest':d[k]=int(d[k])
 assert d['thread_cpu_ns']>0 and d['wall_ns']>0
 if mode=='edit-ray':assert d['operations']==d['changes']==10000 and d['delta_revision']==10001
 return d
def eq(x,y):
 for k in fields:
  if k not in ('thread_cpu_ns','wall_ns','session_inline','window_inline'):assert x[k]==y[k],(k,x,y)
rows=[]
for cpu in selected:
 for mode in modes:
  eq(run('A',mode,cpu),run('B',mode,cpu))
  for i in range(pairs):
   order='AB'if i%2==0 else'BA';d={}
   for x in order:
    d[x]=run(x,mode,cpu);rows.append(dict(cpu=cpu,pair=i,order=order,label=x,**d[x]))
   eq(d['A'],d['B'])
  print('completed',cpu,mode,pairs,flush=True)
with(out/'raw.csv').open('w')as f:
 w=csv.DictWriter(f,fieldnames=['cpu','pair','order','label']+fields);w.writeheader();w.writerows(rows)
def q90(xs):return sorted(xs)[(9*len(xs)+9)//10-1]
summary=[]
for cpu in selected:
 for mode in modes:
  g=[r for r in rows if r['cpu']==cpu and r['mode']==mode]
  a=sorted([r for r in g if r['label']=='A'],key=lambda r:r['pair']);b=sorted([r for r in g if r['label']=='B'],key=lambda r:r['pair'])
  x=[v['thread_cpu_ns']/u['thread_cpu_ns']for u,v in zip(a,b)];y=[v['wall_ns']/u['wall_ns']for u,v in zip(a,b)]
  d=dict(cpu=cpu,mode=mode,pairs=len(x),A_median_cpu_ns=st.median([u['thread_cpu_ns']for u in a]),B_median_cpu_ns=st.median([v['thread_cpu_ns']for v in b]),paired_cpu_median_ratio=st.median(x),paired_cpu_p90_ratio=q90(x),paired_wall_median_ratio=st.median(y),paired_wall_p90_ratio=q90(y),B_cpu_wins=sum(v<1 for v in x))
  print(d);summary.append(d)
with(out/'summary.csv').open('w')as f:
 w=csv.DictWriter(f,fieldnames=list(summary[0]));w.writeheader();w.writerows(summary)
print('PASS',len(rows)//2,'balanced exact A/B layout workload pairs, same digests/revisions/owner caps and delta backing')
