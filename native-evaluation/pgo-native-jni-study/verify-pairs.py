#!/usr/bin/env python3
"""Independent exact held-out matrix, proof and rational CPU/wall/tail recompute."""
from collections import defaultdict
from fractions import Fraction as F
from pathlib import Path
import csv,math,statistics as st,sys
assert len(sys.argv)==3
with Path(sys.argv[1]).open()as f:rows=list(csv.DictReader(f))
with Path(sys.argv[2]).open()as f:summary=list(csv.DictReader(f))
assert len(rows)==1728 and len(summary)==352
legacy=[('cold',1),('look',20),('place',1),('remove',1)];finite=[('open',1),('cold',1),('controls',20),('before-craft',1),('crafted',1),('placed',1),('save',1),('far-shift',1),('far',1),('far-look',1),('reopen',1),('reopen-frame',1)]
expected=[(route,stage,i)for route,ss in [('legacy-float',legacy),('legacy-packed',legacy),('finite-cache',finite),('finite-diagnostic',finite)]for stage,n in ss for i in range(n)];assert len(expected)==108
run=defaultdict(list);buckets=defaultdict(list);clocks=['primary_cpu_ns','primary_wall_ns','total_cpu_ns','total_wall_ns'];ref={};sequence=defaultdict(list)
for r in rows:
 a,i,arm=int(r['affinity']),int(r['pair']),r['arm'];route,stage,n=r['route'],r['stage'],int(r['index']);assert 0<=i<4 and arm in ('A','B')and r['order']==('AB'if i%2==0 else 'BA')
 k=route,stage,n;proof=(r['pixel_sha256'],r['work_sha256'],r['save_sha256']);ev=stage in ('open','save','far-shift','reopen');assert (proof[0]=='none')==ev
 for h in proof[1:]if ev else proof:assert len(h)==64 and set(h)<=set('0123456789abcdef')
 if k in ref:assert proof==ref[k]
 else:ref[k]=proof
 run[a,i,arm].append(k);buckets[a,i,arm,route,stage].append(r);buckets[a,i,arm,route,'sum_measured'].append(r)
 for c in clocks:assert int(r[c])>0
 for k in ('cpu','wall'):assert int(r[f'total_{k}_ns'])>=int(r[f'primary_{k}_ns'])
 if (route,stage,n)==expected[0]:sequence[a].append((i,arm))
assert len(run)==16 and all(v==expected for v in run.values())and len(sequence)==2 and all(v==[(i,arm)for i in range(4)for arm in ('AB'if i%2==0 else 'BA')]for v in sequence.values())
assert len(ref)==108
# For F256 exact byte saves: open through pre-save unchanged, saved wire
# remains through shifts and reopened frame; each held-out route distinct.
for route in ('finite-cache','finite-diagnostic'):
 initial=ref[route,'open',0][2];saved=ref[route,'save',0][2];assert initial!=saved
 assert all(ref[k][2]==initial for k in ref if k[0]==route and k[1]in ('open','cold','controls','before-craft','crafted','placed'))
 assert all(ref[k][2]==saved for k in ref if k[0]==route and k[1]in ('save','far-shift','far','far-look','reopen','reopen-frame'))
for route in ('legacy-float','legacy-packed'):
 initial=ref[route,'cold',0][2];assert ref[route,'place',0][2]!=initial and ref[route,'remove',0][2]==initial
 assert all(ref[route,'look',i][2]==initial for i in range(20))
seen=set()
for r in summary:
 a,route,stage,c,m=int(r['affinity']),r['route'],r['stage'],r['clock'],r['stat'];key=a,route,stage,c,m;assert key not in seen and c in clocks and m in ('single','median','p95','p99','sum');seen.add(key)
 def val(i,arm):
  v=sorted(int(x[c])for x in buckets[a,i,arm,route,stage]);
  if m=='sum':assert stage=='sum_measured';return F(sum(v))
  if m=='single':assert len(v)==1;return F(v[0])
  assert len(v)==20
  return F(v[9]+v[10],2)if m=='median'else F(v[18 if m=='p95'else 19])
 x=[val(i,'A')for i in range(4)];y=[val(i,'B')for i in range(4)];d=[100*(b/a-1)for a,b in zip(x,y)]
 for name,expect in [('a_median_ns',st.median(x)),('b_median_ns',st.median(y)),('median_paired_pct',st.median(d)),('worst_paired_pct',max(d))]:assert math.isclose(float(r[name]),float(expect),rel_tol=1e-10,abs_tol=1e-8),(key,name)
 assert int(r['wins'])==sum(b<a for a,b in zip(x,y))and int(r['ties'])==sum(b==a for a,b in zip(x,y))
assert len(seen)==352
print('PASS 1728 exact held-out rows/16 fresh JVMs/8 balanced pairs and 352 independent rational timing summaries incl per-run P95/P99; exact work/pixel/save, explicit legacy revert and finite save/reopen identity')
