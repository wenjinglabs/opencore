#!/usr/bin/env python3
"""Independent recompute of actual 20-stage A/B renderer pairs."""
import csv,statistics as st,sys,math
from fractions import Fraction as F
from pathlib import Path
from collections import defaultdict
assert len(sys.argv)==3
with Path(sys.argv[1]).open()as f:rows=list(csv.DictReader(f))
with Path(sys.argv[2]).open()as f:summary=list(csv.DictReader(f))
assert len(rows)==320 and len(summary)==240
pinned=Path(__file__).resolve().parent.parent/'scene3-transient-upload-study/results/baseline-profile.csv'
with pinned.open()as f:original={(int(r['profile']),r['stage']):r for r in csv.DictReader(f)}
assert len(original)==20
proof=['mode','sections','draws','hits','rebuilds','upload_bytes','pixel_sha256','state_sha256'];clocks=[f'{p}_{k}_ns'for p in ('draw','present','total')for k in ('cpu','wall')]
g={};seq=defaultdict(list)
for r in rows:
 a,i,p=int(r['affinity']),int(r['pair']),int(r['profile']);label=r['stage'];arm=r['arm'];assert 0<=i<4 and arm in ('A','B')and r['order']==('AB'if i%2==0 else 'BA');k=a,i,p,label,arm;assert k not in g;g[k]=r
 o=original[p,label];assert r['mode']==o['receipt_mode']and r['sections']=='18'and r['draws']==o['draw_calls']and r['hits']==o['hits']and r['rebuilds']==o['rebuilds']and r['upload_bytes']==o['receipt_upload_bytes']and r['pixel_sha256']==o['pixel_sha256']
 for k in ('pixel_sha256','state_sha256'):assert len(r[k])==64 and set(r[k])<=set('0123456789abcdef')
 for c in clocks:assert int(r[c])>0
 for k in ('cpu','wall'):assert int(r[f'total_{k}_ns'])>=int(r[f'draw_{k}_ns'])+int(r[f'present_{k}_ns'])
 if p==0 and label=='cold':seq[a].append((i,arm))
assert len(seq)==2 and all(v==[(i,arm)for i in range(4)for arm in ('AB'if i%2==0 else 'BA')]for v in seq.values())
for a,i,p,l,arm in g:
 r=g[a,i,p,l,arm];q=g[a,i,p,l,'B'if arm=='A'else 'A'];assert all(r[x]==q[x]for x in proof);assert r['pixel_sha256']==g[a,i,1-p,l,arm]['pixel_sha256']
seen=set()
for r in summary:
 a,p,l,c=int(r['affinity']),int(r['profile']),r['stage'],r['clock'];k=a,p,l,c;assert k not in seen and c in clocks;seen.add(k)
 x=[int(g[a,i,p,l,'A'][c])for i in range(4)];y=[int(g[a,i,p,l,'B'][c])for i in range(4)];d=[100*(F(b,a)-1)for a,b in zip(x,y)]
 for name,v in [('a_median_ns',st.median(x)),('b_median_ns',st.median(y)),('paired_median_pct',st.median(d)),('worst_paired_pct',max(d))]:assert math.isclose(float(r[name]),float(v),abs_tol=1e-8,rel_tol=1e-10),(k,name)
 assert int(r['wins'])==sum(b<a for a,b in zip(x,y))and int(r['ties'])==sum(a==b for a,b in zip(x,y))
assert len(seen)==240
print('PASS complete 320 measured actual frame rows/16 fresh JVMs/8 balanced pairs, 240 rational recomputed stage CPU/wall median/worst/wins, exact old-trace work/pixels and paired state')
