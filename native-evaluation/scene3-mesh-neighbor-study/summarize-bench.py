#!/usr/bin/env python3
"""Exact balanced mesh-only triplet summaries; no physical FPS inference."""
from pathlib import Path
from collections import defaultdict,Counter
from fractions import Fraction as F
import csv,statistics as st,sys
assert len(sys.argv)==4
items=[];total=0
for affinity,file in zip((0,1),map(Path,sys.argv[1:3])):
 raw=list(csv.DictReader(file.open()));assert len(raw)==396;total+=len(raw);g=defaultdict(dict)
 for r in raw:
  assert r['arm']in ('A','B','C')and sorted(r['order'])==list('ABC');idx=int(r['triplet']);assert 0<=idx<12
  key=r['case'],idx;assert r['arm']not in g[key];g[key][r['arm']]=r
  assert int(r['builds'])>0 and int(r['cpu_ns'])>0 and int(r['wall_ns'])>0 and 6*int(r['known_faces'])==int(r['vertices_per_pass'])
  assert len(r['digest'])==16 and set(r['digest'])<=set('0123456789abcdef')
 cases=list(dict.fromkeys(k[0]for k in g));assert len(cases)==11
 same=['order','builds','vertices_per_pass','capacity_bytes','known_faces','deferred_faces','unsupported','digest']
 for c in cases:
  groups=[g[c,i]for i in range(12)];assert all(set(q)==set('ABC')for q in groups);assert all(len({q[a][k]for a in 'ABC'})==1 for q in groups for k in same)
  assert all(len({q['A'][k]for q in groups})==1 for k in same[1:]);assert Counter(q['A']['order']for q in groups)=={s:2 for s in ('ABC','CBA','BAC','CAB','ACB','BCA')}
  for arm in ('B','C'):
   for clock in ('cpu_ns','wall_ns'):
    a=[int(q['A'][clock])for q in groups];b=[int(q[arm][clock])for q in groups];ratios=[100*(F(y,x)-1)for x,y in zip(a,b)];n=int(groups[0]['A']['builds'])
    items.append(dict(affinity=affinity,case=c,arm=arm,clock=clock,builds=n,a_median_ns_per_build=float(st.median(F(x,n)for x in a)),b_median_ns_per_build=float(st.median(F(y,n)for y in b)),median_paired_pct=float(st.median(ratios)),worst_paired_pct=float(max(ratios)),wins=sum(y<x for x,y in zip(a,b)),ties=sum(y==x for x,y in zip(a,b)),capacity_bytes=groups[0]['A']['capacity_bytes'],digest=groups[0]['A']['digest']))
assert total==792 and len(items)==88
with Path(sys.argv[3]).open('x')as f:w=csv.DictWriter(f,fieldnames=list(items[0]));w.writeheader();w.writerows(items)
print('PASS 792 actual mesh-only rows/264 fully balanced triplets,88 independent paired median/worst/wins and capacity/digest summaries')
