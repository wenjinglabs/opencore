#!/usr/bin/env python3
import csv,statistics as st,sys
from pathlib import Path
out=csv.writer(sys.stdout,lineterminator='\n');out.writerow(['affinity','case','work','comparison','metric','operations','groups','a_median_ns','b_median_ns','median_delta_percent','paired_median_percent','a_p95_ns','b_p95_ns','p95_delta_percent','wins_b'])
for p in map(Path,sys.argv[1:]):
 g={}
 for r in csv.DictReader(p.open()):g.setdefault((r['case'],r['work']),{}).setdefault(int(r['group']),[]).append(r)
 assert len(g)==12
 for (case,work),gg in g.items():
  assert len(gg)==18 and set(gg)==set(range(18));orders=[]
  for rr in gg.values():
   assert len(rr)==3 and len({r['order']for r in rr})==1 and ''.join(r['variant']for r in rr)==rr[0]['order']
   assert len({(r['operations'],r['digest'])for r in rr})==1;orders.append(rr[0]['order'])
  assert len(set(orders))==6 and all(orders.count(x)==3 for x in set(orders))
  assert len({(r['operations'],r['digest'])for rr in gg.values()for r in rr})==1
  den=int(gg[0][0]['operations'])
  for a,b in [('A','B'),('A','C'),('B','C')]:
   for metric in ('cpu','wall'):
    pairs=[{r['variant']:int(r[metric+'_ns'])/den for r in rr}for rr in gg.values()]
    aa=[x[a]for x in pairs];bb=[x[b]for x in pairs];assert min(aa+bb)>0
    ma,mb=st.median(aa),st.median(bb);pa,pb=max(aa),max(bb)
    out.writerow([p.stem,case,work,f'{a}_{b}',metric,den,18,*[f'{x:.3f}' for x in [ma,mb,(mb/ma-1)*100,st.median([(y/x-1)*100 for x,y in zip(aa,bb)]),pa,pb,(pb/pa-1)*100]],sum(y<x for x,y in zip(aa,bb))])
