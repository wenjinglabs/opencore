#!/usr/bin/env python3
import csv,statistics as st,sys
from pathlib import Path
o=csv.writer(sys.stdout,lineterminator='\n');o.writerow(['affinity','case','metric','operations','groups','a_median_per_op','b_median_per_op','median_delta_percent','paired_median_percent','a_p95_per_op','b_p95_per_op','p95_delta_percent','wins_b'])
seen={}
for p in map(Path,sys.argv[1:]):
 g={}
 for r in csv.DictReader(p.open()):g.setdefault(r['case'],{}).setdefault(int(r['group']),[]).append(r)
 assert len(g)==5
 for c,gg in g.items():
  assert len(gg)==18 and set(gg)==set(range(18));orders=[]
  for rr in gg.values():
   assert len(rr)==2 and len({r['order']for r in rr})==1 and ''.join(r['variant']for r in rr)==rr[0]['order'];orders.append(rr[0]['order'])
   assert len({tuple(r[k]for k in ('operations','digest','info','parse','control','accepted'))for r in rr})==1
  assert sorted(orders)==['AB']*9+['BA']*9
  den=2048 if c=='route_mixed' else 8192;i=0 if c=='checked_raw' else den;pa=0 if c=='raw_info' else den;co=den if c in ('mixed_native','route_mixed')else 0
  for rr in gg.values():
   for r in rr:
    assert tuple(int(r[k])for k in ('operations','info','parse','control','accepted'))==(den,i,pa,co,co)
    assert seen.setdefault(c,r['digest'])==r['digest']
  for metric,col in [('cpu','cpu_ns'),('wall','wall_ns'),('java_alloc','java_alloc_bytes')]:
   pp=[{r['variant']:int(r[col])/den for r in rr}for rr in gg.values()];aa=[r['A']for r in pp];bb=[r['B']for r in pp];assert min(aa+bb)>=0
   ma,mb=st.median(aa),st.median(bb);pa,pb=max(aa),max(bb)
   f=lambda x:'' if x is None else f'{x:.3f}'
   vs=[ma,mb,(mb/ma-1)*100 if ma else None,st.median([(y/x-1)*100 for x,y in zip(aa,bb)]) if min(aa)>0 else None,pa,pb,(pb/pa-1)*100 if pa else None]
   o.writerow([p.stem,c,metric,den,18,*map(f,vs),sum(y<x for x,y in zip(aa,bb))])
