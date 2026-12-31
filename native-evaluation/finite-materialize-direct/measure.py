#!/usr/bin/env python3
"""Deterministic independent process AB/BA pairs, actual per-operation CPU/wall.
Run on exclusively agreed logical CPUs. Filesystem chosen by MATERIAL_ROOT.
"""
import csv, pathlib, subprocess, sys, os, statistics, math
def quant(a,q):return sorted(a)[math.ceil(len(a)*q)-1]
def median(a):return statistics.median(a)
bins=dict(zip(('A','B'),sys.argv[1:3]));dest=pathlib.Path(sys.argv[3]);cpus=[int(x)for x in sys.argv[4].split(',')];groups=int(sys.argv[5]);samples=int(sys.argv[6]);assert groups%2==0 and 0<groups<=32 and 0<samples<=16
kinds=['empty','sparse','dense','remote'];modes=['direct','open','verify','shift','save-noop','save-edit']if len(sys.argv)==7 else sys.argv[7].split(',')
assert all(x in['direct','open','verify','shift','save-noop','save-edit']for x in modes)
env=dict(os.environ);rows=[];summary=[]
for cpu in cpus:
 for kind in kinds:
  for mode in modes:
   pair={t:[]for t in('cpu_ns','wall_ns')};op={a:{t:[]for t in pair}for a in'AB'}
   for g in range(groups):
    order='AB' if g%2==0 else'BA';got={}
    for arm in order:
     out=subprocess.check_output(['taskset','-c',str(cpu),bins[arm],kind,mode,str(samples)],env=env,text=True)
     x=list(csv.DictReader(out.splitlines()));assert len(x)==samples
     expected='direct-32x18' if mode=='direct' else mode
     assert all(r['kind']==kind and r['mode']==expected and int(r['sample'])==i and all(int(r[t])>0 for t in pair)for i,r in enumerate(x))
     got[arm]=x
     for r in x:
      rows.append(dict(cpu=cpu,group=g,order=order,arm=arm,**r))
      for t in pair:op[arm][t].append(int(r[t]))
    for a,b in zip(got['A'],got['B']):
     for k in ('kind','mode','sample','entries','wire_bytes','digest','material_calls','overlay_entries','material_cells','alloc_requests','cumulative_requested','incremental_peak'):
      assert a[k]==b[k],(cpu,kind,mode,g,k,a[k],b[k])
    for t in pair:pair[t].append(median([int(r[t])for r in got['B']])/median([int(r[t])for r in got['A']]))
   for t,v in pair.items():
    A=op['A'][t];B=op['B'][t];summary.append(dict(cpu=cpu,kind=kind,mode=mode,clock=t,groups=groups,samples=samples,A_median_ns=median(A),B_median_ns=median(B),A_P95_ns=quant(A,.95),B_P95_ns=quant(B,.95),paired_median=median(v),paired_P90=quant(v,.9),wins=sum(x<1 for x in v)))
   print(cpu,kind,mode,'cpu',round(summary[-2]['paired_median'],3),round(summary[-2]['paired_P90'],3),'wall',round(summary[-1]['paired_median'],3),round(summary[-1]['paired_P90'],3),flush=True)
   # Incrementally checkpoint only complete balanced case combinations.
   for out,z in [(dest,rows),(dest.with_name(dest.stem+'-summary.csv'),summary)]:
    tmp=out.with_suffix(out.suffix+'.tmp')
    with tmp.open('w',newline='')as f:
     w=csv.DictWriter(f,fieldnames=z[0].keys());w.writeheader();w.writerows(z)
    tmp.replace(out)
