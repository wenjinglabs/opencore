#!/usr/bin/env python3
"""Recompute every pair and allocation statistic from exact raw CSV."""
from collections import defaultdict
from statistics import median
from fractions import Fraction
import csv,sys,math
from pathlib import Path
src=[Path(p) for p in sys.argv[1:]]
rows=[r for p in src for r in csv.DictReader(p.open())]
groups=defaultdict(dict);samples=defaultdict(list);data=defaultdict(list)
for r in rows:
 key=tuple(r[k]for k in ('instrument','cpu','kind','mode','entries','group'))
 arm=r['arm'];sample=int(r['sample'])
 a=groups[key].setdefault(arm,{})
 assert sample not in a;a[sample]=r
for key,p in groups.items():
 assert set(p)=={'A','B'} and set(p['A'])==set(p['B'])
 order=set(r['order']for q in p.values()for r in q.values());assert order=={('AB'if int(key[-1])%2==0 else'BA')}
 for i in p['A']:
  a,b=p['A'][i],p['B'][i]
  for k in ('kind','mode','entries','sample','wire_bytes','delta_revision','generation','changed','slate','sha256'):assert a[k]==b[k]
  data[key[:-1]].append((a,b))
  for q in (a,b):samples[key[:-1]+(q['arm'],)].append(q)
 for clock in ('cpu_ns','wall_ns'):
  m=[median(int(r[clock])for r in p[arm].values())for arm in ('A','B')]
  groups_ratio=Fraction(m[1])/Fraction(m[0])
  samples[key[:-1]+(clock,)].append(groups_ratio)
def pct(a,p):return sorted(a)[max(0,math.ceil(len(a)*p)-1)]
fieldnames=['instrument','cpu','kind','mode','entries','pairs','samples_per_arm','cpu_med_A_ns','cpu_med_B_ns','cpu_pair_med_ratio','cpu_pair_p90_ratio','cpu_p95_ratio','cpu_wins','wall_med_A_ns','wall_med_B_ns','wall_pair_med_ratio','wall_pair_p90_ratio','wall_p95_ratio','wall_wins','alloc_A','alloc_B','alloc_bytes_A','alloc_bytes_B','peak_A','peak_B','exact_delta_size_A','exact_delta_size_B','sha256']
w=csv.DictWriter(sys.stdout,fieldnames);w.writeheader()
for k,data0 in sorted(data.items()):
 result=dict(zip(fieldnames[:5],k));inst,cpu,kind,mode,n=k
 for c in ('cpu','wall'):
  x=c+'_ns';a,b=[[int(r[x])for r in samples[k+(arm,)]]for arm in ('A','B')]
  ratios=samples[k+(x,)];assert len(ratios)%2==0
  result.update({'pairs':len(ratios),'samples_per_arm':len(a),c+'_med_A_ns':median(a),c+'_med_B_ns':median(b),
   c+'_pair_med_ratio':float(median(ratios)),c+'_pair_p90_ratio':float(pct(ratios,.9)),
   c+'_p95_ratio':pct(b,.95)/pct(a,.95),c+'_wins':sum(x<1 for x in ratios)})
 for fld,x in [('alloc_count','alloc'),('alloc_requested','alloc_bytes'),('peak_requested','peak'),('exact_delta_size_count','exact_delta_size')]:
  for arm,v in [('A',0),('B',1)]:
   vals={int(row[v][fld])for row in data0};assert len(vals)==1,(k,fld,arm,vals)
   result[x+'_'+arm]=next(iter(vals))
 assert len({a['sha256']for a,b in data0})==1
 result['sha256']=data0[0][0]['sha256']
 if inst=='counted':assert result['alloc_B']<result['alloc_A'] and result['alloc_bytes_B']<result['alloc_bytes_A'] and result['peak_B']<=result['peak_A']
 else:assert all(result[x]==0 for x in ('alloc_A','alloc_B','alloc_bytes_A','alloc_bytes_B','peak_A','peak_B','exact_delta_size_A','exact_delta_size_B'))
 w.writerow(result)
print(f'PASS {len(rows)} operation rows / {len(groups)} AB/BA pairs / {len(data)} summaries',file=sys.stderr)
