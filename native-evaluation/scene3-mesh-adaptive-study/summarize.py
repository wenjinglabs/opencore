#!/usr/bin/env python3
"""Predeclared fixed selector gate; never tunes or filters completed raw rows."""
from collections import Counter,defaultdict
from fractions import Fraction as F
from pathlib import Path
import csv,statistics as st,sys
assert len(sys.argv)==5,'usage: summarize.py CPU0.csv CPU1.csv NEW_SUMMARY.csv NEW_GATE.csv'
rows=[];gates=[];same_fields=['builds','vertices_per_pass','capacity_bytes','known_faces','deferred_faces','unsupported','digest','h_selected_sections','h_centers_examined','h_opaque','h_same','h_raw_read_ceiling','h_vetoed_sections'];reference={}
order_set={'ACH','HCA','CAH','HAC','AHC','CHA'}
for affinity,path in zip((0,1),map(Path,sys.argv[1:3])):
 with path.open()as f:r=list(csv.DictReader(f))
 assert len(r)==1152;g=defaultdict(dict)
 for q in r:
  c,i,arm=q['case'],int(q['triplet']),q['arm'];assert arm in ('A','C','H')and q['order']in order_set and 0<=i<24 and arm not in g[c,i];g[c,i][arm]=q
  assert all(int(q[k])>0 for k in ('builds','cpu_ns','wall_ns'))and int(q['known_faces'])*6==int(q['vertices_per_pass'])
  assert len(q['digest'])==16 and set(q['digest'])<=set('0123456789abcdef')
  assert 0<=int(q['h_selected_sections'])<=18 and 0<=int(q['h_same'])<=int(q['h_opaque'])<=int(q['h_centers_examined'])<=18*32
  assert int(q['h_raw_read_ceiling'])==int(q['h_centers_examined'])+6*int(q['h_opaque'])<=18*224 and 0<=int(q['h_vetoed_sections'])<=18
 cases=list(dict.fromkeys(k[0]for k in g));assert len(cases)==16
 for c in cases:
  groups=[g[c,i]for i in range(24)];assert all(set(v)==set('ACH')for v in groups)and Counter(v['A']['order']for v in groups)=={s:4 for s in order_set}
  for v in groups:
   assert all(len({v[a][k]for a in 'ACH'})==1 for k in same_fields+['order'])
   sig=tuple(v['A'][k]for k in same_fields);assert c not in reference or reference[c]==sig;reference[c]=sig
  for arm in ('C','H'):
   for clock in ('cpu_ns','wall_ns'):
    a=[int(q['A'][clock])for q in groups];b=[int(q[arm][clock])for q in groups];n=int(groups[0]['A']['builds']);diff=[100*(F(y,x)-1)for x,y in zip(a,b)];median=st.median(diff);p90=sorted(diff)[21];worst=max(diff)
    rows.append(dict(affinity=affinity,case=c,arm=arm,clock=clock,builds=n,a_median_ns_per_build=float(st.median(F(x,n)for x in a)),other_median_ns_per_build=float(st.median(F(x,n)for x in b)),median_paired_pct=float(median),p90_paired_pct=float(p90),worst_paired_pct=float(worst),wins=sum(y<x for x,y in zip(a,b)),ties=sum(x==y for x,y in zip(a,b)),h_selected_sections=groups[0]['A']['h_selected_sections'],capacity_bytes=groups[0]['A']['capacity_bytes'],digest=groups[0]['A']['digest']))
    if arm=='H'and clock=='cpu_ns':
     # Exactly the signed predeclared threshold. Authored terrain need
     # >=15% median improvement on both pins; all other controls <=3%
     # median overhead and <=5% P90 paired regression on EACH pin.
     target=c.startswith('terrain-');passed=median<=-15 if target else median<=3 and p90<=5
     gates.append(dict(affinity=affinity,case=c,target=target,median_paired_pct=float(median),p90_paired_pct=float(p90),passes=passed,gate='median<=-15%'if target else 'median<=3% AND paired P90<=5%'))
assert len(rows)==128 and len(gates)==32
for p,r in zip(map(Path,sys.argv[3:]),(rows,gates)):
 with p.open('x')as f:w=csv.DictWriter(f,fieldnames=list(r[0]));w.writeheader();w.writerows(r)
print('PASS proof 2304 rows/768 balanced groups/128 exact CPU+wall summaries; fixed selector decision',sum(q['passes']for q in gates),'of32 gates passed;', 'CANDIDATE PASSES LOCAL ONLY'if all(q['passes']for q in gates)else 'REJECT NO INTEGRATION')
