#!/usr/bin/env python3
"""Independently check complete formal timing matrix and exact output identity."""
from collections import defaultdict
from fractions import Fraction
from pathlib import Path
import csv,math,statistics as st,sys
assert len(sys.argv)==3
with Path(sys.argv[1]).open() as f:rows=list(csv.DictReader(f))
with Path(sys.argv[2]).open() as f:summary=list(csv.DictReader(f))
# Four balanced pairs per profile/work/affinity, 32 actual frames per fresh run.
assert len(rows)==2048 and len(summary)==144
raw=defaultdict(list)
clocks=[f'{phase}_{kind}_ns'for phase in ('draw','present','total')for kind in ('cpu','wall')]
for r in rows:
 p=int(r['profile']);a=int(r['affinity']);w=r['work'];i=int(r['pair']);v=r['variant'];s=int(r['sample'])
 assert p in (0,1)and w in ('steady','look')and 0<=i<4 and v in ('A','B')and 0<=s<32 and r['order']==('AB'if i%2==0 else 'BA')
 assert int(r['mode'])==p+1 and (int(r['sections']),int(r['draws']))==(18,18)and (int(r['hits']),int(r['rebuilds']))==((18,0)if p==0 else (0,18))
 for c in clocks:assert int(r[c])>0
 for k in ('cpu','wall'):assert int(r[f'total_{k}_ns'])>=int(r[f'draw_{k}_ns'])+int(r[f'present_{k}_ns'])
 for c in ('pixel_sha256','state_sha256'):assert len(r[c])==64 and set(r[c])<=set('0123456789abcdef')
 raw[a,p,w,i,v].append(r)
assert len(raw)==64 and len({a for a,*_ in raw})==2
for k,g in raw.items():
 assert [int(r['sample'])for r in g]==list(range(32))
 # Same work, exact state and pixels every A/B pair. Pixel parity also
 # across the two actual profile paths for each identical scenario.
 alt=raw[(*k[:-1], 'A'if k[-1]=='B'else 'B')];other=raw[k[0],1-k[1],*k[2:]]
 for x,y,z in zip(g,alt,other):
  assert all(x[c]==y[c]for c in ('mode','sections','draws','hits','rebuilds','pixel_sha256','state_sha256'))
  assert x['pixel_sha256']==z['pixel_sha256']
# Each pin/profile/work sequence has actual AB/BA ordering, not just labels.
for a in {k[0]for k in raw}:
 for p in (0,1):
  for w in ('steady','look'):
   seq=[(int(r['pair']),r['variant'])for r in rows if int(r['affinity'])==a and int(r['profile'])==p and r['work']==w and r['sample']=='0']
   assert seq==[(i,v)for i in range(4)for v in ('AB'if i%2==0 else 'BA')]
seen=set()
for z in summary:
 a,p,w,c,metric=int(z['affinity']),int(z['profile']),z['work'],z['clock'],z['stat'];assert c in clocks and metric in ('median','p95','p99')
 key=(a,p,w,c,metric);assert key not in seen;seen.add(key)
 def value(k):
  xs=sorted(int(r[c])for r in raw[k]);return Fraction(xs[15]+xs[16],2)if metric=='median'else Fraction(xs[30 if metric=='p95'else 31])
 x=[value((a,p,w,i,'A'))for i in range(4)];y=[value((a,p,w,i,'B'))for i in range(4)]
 ratios=[100*(b/a-1)for a,b in zip(x,y)]
 for name,expected in [('a_median_ns',st.median(x)),('b_median_ns',st.median(y)),('median_paired_pct',st.median(ratios)),('worst_paired_pct',max(ratios))]:assert math.isclose(float(z[name]),float(expected),rel_tol=1e-10,abs_tol=1e-8),(key,name)
 assert int(z['wins'])==sum(b<a for a,b in zip(x,y))and int(z['ties'])==sum(b==a for a,b in zip(x,y))
assert len(seen)==144
print('PASS complete 2048 actual frame samples,64 fresh runs/32 balanced A/B pairs,144 independent CPU/wall median/P95/P99 summaries, exact work/receipt/paired and cross-profile pixel identities')
