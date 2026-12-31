#!/usr/bin/env python3
"""Independent paired raw timing aggregation, exact digest/work/invariants."""
import csv,sys,math
from collections import defaultdict
from statistics import median
from fractions import Fraction
from pathlib import Path
r=[x for p in sys.argv[1:]for x in csv.DictReader(Path(p).open())]
g=defaultdict(dict);a=defaultdict(list);ratios=defaultdict(list)
for x in r:
 k=(x['cpu'],x['mode'],int(x['group']));v=g[k].setdefault(x['arm'],{});i=int(x['sample'])
 assert i not in v;v[i]=x
for (cpu,mode,n),v in g.items():
 assert set(v)=={'A','B'}and set(v['A'])==set(v['B']);order='AB'if n%2==0 else'BA'
 for i,x in v['A'].items():
  y=v['B'][i];assert x['order']==y['order']==order;assert all(x[k]==y[k]for k in ('work','digest','sample','mode'))
  a[cpu,mode,'A'].append(x);a[cpu,mode,'B'].append(y)
 for key in ('cpu_ns','wall_ns'):
  av,bv=(median(int(x[key])for x in v[k].values())for k in ('A','B'))
  ratios[cpu,mode,key].append(Fraction(bv)/Fraction(av))
def pct(x,p):return sorted(x)[math.ceil(len(x)*p)-1]
fields=['cpu','mode','pairs','ops_per_arm','work','digest','cpu_med_A_ns','cpu_med_B_ns','cpu_pair_med','cpu_pair_p90','cpu_p95','cpu_wins','wall_med_A_ns','wall_med_B_ns','wall_pair_med','wall_pair_p90','wall_p95','wall_wins']
w=csv.DictWriter(sys.stdout,fields);w.writeheader()
for cpu,mode in sorted({k[:2]for k in a}):
 av,bv=(a[cpu,mode,k]for k in ('A','B'))
 assert len(av)==len(bv)
 work={x['work']for x in av+bv};dig={x['digest']for x in av+bv};assert len(work)==len(dig)==1
 d=dict(cpu=cpu,mode=mode,ops_per_arm=len(av),work=next(iter(work)),digest=next(iter(dig)))
 for k in ('cpu','wall'):
  key=k+'_ns';x,y=([int(z[key])for z in v]for v in (av,bv));r0=ratios[cpu,mode,key]
  d.update({'pairs':len(r0),k+'_med_A_ns':median(x),k+'_med_B_ns':median(y),k+'_pair_med':float(median(r0)),k+'_pair_p90':float(pct(r0,.9)),k+'_p95':pct(y,.95)/pct(x,.95),k+'_wins':sum(z<1 for z in r0)})
 w.writerow(d)
print(f'PASS {len(r)} rows / {len(g)} AB/BA pairs / {len(a)//2} summary records exact work/digest',file=sys.stderr)
