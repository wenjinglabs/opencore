#!/usr/bin/env python3
"""Exact three-way raw pairing, digest parity, each paired ratio/medians/tails."""
from collections import defaultdict
from pathlib import Path
from statistics import median
from fractions import Fraction
import csv,sys,itertools,math
orders=[''.join(x)for x in itertools.permutations('ABC')]
r=[x for p in sys.argv[1:]for x in csv.DictReader(Path(p).open())];g=defaultdict(dict);a=defaultdict(list);rr=defaultdict(list)
for x in r:
 k=(x['cpu'],x['mode'],int(x['group']));v=g[k].setdefault(x['arm'],{});i=int(x['sample']);assert i not in v;v[i]=x
for (cpu,mode,n),v in g.items():
 assert set(v)==set('ABC') and set(v['A'])==set(v['B'])==set(v['C'])
 for i,x in v['A'].items():
  y,z=v['B'][i],v['C'][i];assert x['order']==y['order']==z['order']==orders[n%6]
  assert all(x[k]==y[k]==z[k]for k in ('mode','sample','work','digest'))
  for arm,q in zip('ABC',(x,y,z)):a[cpu,mode,arm].append(q)
 for clock in ('cpu_ns','wall_ns'):
  m={k:median(int(x[clock])for x in v[k].values())for k in 'ABC'}
  for left,right in (('A','B'),('A','C'),('B','C')):
   rr[cpu,mode,left,right,clock].append(Fraction(m[right])/Fraction(m[left]))
def pct(x,p):return sorted(x)[math.ceil(len(x)*p)-1]
fields=['cpu','mode','baseline','candidate','pairs','ops_per_arm','work','digest','cpu_med_base_ns','cpu_med_candidate_ns','cpu_pair_med','cpu_pair_p90','cpu_p95','cpu_wins','wall_med_base_ns','wall_med_candidate_ns','wall_pair_med','wall_pair_p90','wall_p95','wall_wins']
w=csv.DictWriter(sys.stdout,fields);w.writeheader()
for cpu,mode in sorted({k[:2]for k in a}):
 assert len(a[cpu,mode,'A'])==len(a[cpu,mode,'B'])==len(a[cpu,mode,'C'])
 for left,right in (('A','B'),('A','C'),('B','C')):
  x,y=(a[cpu,mode,k]for k in (left,right))
  work={q['work']for q in x+y};dig={q['digest']for q in x+y};assert len(work)==len(dig)==1
  d=dict(cpu=cpu,mode=mode,baseline=left,candidate=right,ops_per_arm=len(x),work=next(iter(work)),digest=next(iter(dig)))
  for k in ('cpu','wall'):
   clock=k+'_ns';u,v=([int(z[clock])for z in q]for q in (x,y));ratios=rr[cpu,mode,left,right,clock];assert len(ratios)%6==0
   d.update({'pairs':len(ratios),k+'_med_base_ns':median(u),k+'_med_candidate_ns':median(v),k+'_pair_med':float(median(ratios)),k+'_pair_p90':float(pct(ratios,.9)),k+'_p95':pct(v,.95)/pct(u,.95),k+'_wins':sum(z<1 for z in ratios)})
  w.writerow(d)
print(f'PASS {len(r)} rows / {len(g)} complete balanced ABC permutation groups / {len(a)} comparison summary records exact work/digest',file=sys.stderr)
