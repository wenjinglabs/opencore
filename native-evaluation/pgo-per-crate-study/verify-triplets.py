#!/usr/bin/env python3
"""Independent exact A/S/F matrix, rational summary and fixed prospective gate."""
from collections import defaultdict
from fractions import Fraction as F
from pathlib import Path
import csv,math,statistics as st,sys
assert len(sys.argv)==4
with Path(sys.argv[1]).open()as f:rows=list(csv.DictReader(f))
with Path(sys.argv[2]).open()as f:summary=list(csv.DictReader(f))
assert len(rows)==4860 and len(summary)==880
legacy=[('cold',1),('look',20),('place',1),('remove',1)];d224=[('open',1),('cold',1),('controls',20),('before-remove',1),('removed',1),('save',1),('reopen',1),('reopen-frame',1)];finite=[('open',1),('cold',1),('controls',20),('before-craft',1),('crafted',1),('placed',1),('save',1),('far-shift',1),('far',1),('far-look',1),('reopen',1),('reopen-frame',1)];routes=[('legacy-float',legacy),('legacy-packed',legacy),('editable-3d-old',d224),('finite-cache',finite),('finite-diagnostic',finite)]
keys=[(r,s,i)for r,ss in routes for s,n in ss for i in range(n)];assert len(keys)==135
orders=('ASF','FSA','SAF','FAS','AFS','SFA');clocks=['primary_cpu_ns','primary_wall_ns','total_cpu_ns','total_wall_ns'];run=defaultdict(list);buckets=defaultdict(list);proof={};seq=defaultdict(list)
for row in rows:
 a,i,v=int(row['affinity']),int(row['triplet']),row['arm'];route,stage,n=row['route'],row['stage'],int(row['index']);k=(route,stage,n);assert 0<=i<6 and v in ('A','S','F')and row['order']==orders[i]
 q=(row['pixel_sha256'],row['work_sha256'],row['save_sha256']);ev=stage in ('open','save','far-shift','reopen');assert (q[0]=='none')==ev
 for z in q[1:]if ev else q:assert len(z)==64 and all(c in '0123456789abcdef'for c in z)
 if k in proof:assert proof[k]==q
 else:proof[k]=q
 run[a,i,v].append(k);buckets[a,i,v,route,stage].append(row);buckets[a,i,v,route,'sum_measured'].append(row)
 if k==keys[0]:seq[a].append((i,v))
 for c in clocks:assert int(row[c])>0
 for t in ('cpu','wall'):assert int(row[f'total_{t}_ns'])>=int(row[f'primary_{t}_ns'])
assert len(run)==36 and all(v==keys for v in run.values())and len(seq)==2 and all(v==[(i,x)for i,order in enumerate(orders)for x in order]for v in seq.values())and len(proof)==135
for route in ('legacy-float','legacy-packed'):
 original=proof[route,'cold',0][2];assert all(proof[route,'look',i][2]==original for i in range(20));assert proof[route,'place',0][2]!=original and proof[route,'remove',0][2]==original
for route in ('finite-cache','finite-diagnostic','editable-3d-old'):
 original=proof[route,'open',0][2];saved=proof[route,'save',0][2];assert original!=saved
 ss=dict(routes)[route];before=True
 for stage,n in ss:
  if stage=='save':before=False
  assert all(proof[route,stage,i][2]==(original if before else saved)for i in range(n))
seen={}
for r in summary:
 a,route,s,c,m,arm=int(r['affinity']),r['route'],r['stage'],r['clock'],r['stat'],r['arm'];key=a,route,s,c,m,arm;assert key not in seen and c in clocks and arm in ('S','F');seen[key]=r
 def val(i,v):
  xs=sorted(int(q[c])for q in buckets[a,i,v,route,s]);assert xs
  if m=='sum':assert s=='sum_measured';return F(sum(xs))
  if m=='single':assert len(xs)==1;return F(xs[0])
  assert len(xs)==20
  return F(xs[9]+xs[10],2)if m=='median'else F(xs[18]if m=='p95'else xs[19])
 x=[val(i,'A')for i in range(6)];y=[val(i,arm)for i in range(6)];d=[100*(b/a-1)for a,b in zip(x,y)]
 for n,v in [('a_median_ns',st.median(x)),('other_median_ns',st.median(y)),('median_paired_pct',st.median(d)),('worst_paired_pct',max(d))]:assert math.isclose(float(r[n]),float(v),abs_tol=1e-8,rel_tol=1e-10),(key,n)
 assert int(r['wins'])==sum(b<a for a,b in zip(x,y))and int(r['ties'])==sum(a==b for a,b in zip(x,y))
assert len(seen)==880
# Fixed before timing in README. Cold median threshold only; hot repeated
# S CPU and wall median / tail criteria per route incl old controls.
gate=[]
for a in seq:
 for route in ('finite-cache','finite-diagnostic'):
  for stage in ('open','save','reopen'):
   q=seen[a,route,stage,'total_cpu_ns','single','S'];v=float(q['median_paired_pct']);gate.append(dict(affinity=a,route=route,stage=stage,clock='total_cpu_ns',median_pct=v,p95_pct='',p99_pct='',pass_gate=v<=-15,criterion='cold median <= -15%'))
 for route,_ in routes:
  stage='look'if route.startswith('legacy')else 'controls'
  for clock in ('total_cpu_ns','total_wall_ns'):
   m,p95,p99=[float(seen[a,route,stage,clock,x,'S']['median_paired_pct'])for x in ('median','p95','p99')];gate.append(dict(affinity=a,route=route,stage=stage,clock=clock,median_pct=m,p95_pct=p95,p99_pct=p99,pass_gate=m<=3 and p95<=5 and p99<=5,criterion='hot median <= +3%, P95/P99 <= +5%'))
assert len(gate)==32
with Path(sys.argv[3]).open('x')as f:w=csv.DictWriter(f,fieldnames=list(gate[0]));w.writeheader();w.writerows(gate)
print('PASS exact 4860 row A/S/F /36 fresh JVM/12 balanced triplets/880 rational summaries and unchanged legacy undo/whole saved reopen; fixed prospective S gate',sum(x['pass_gate']for x in gate),'of32;', 'PASS LOCAL HOST HYPOTHESIS'if all(x['pass_gate']for x in gate)else 'REJECT DEFAULT')
