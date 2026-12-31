#!/usr/bin/env python3
from pathlib import Path
import csv,sys,statistics as st,math
out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow(['affinity','case','work','comparison','metric','unit','groups','a_median_ns','b_median_ns','median_delta_percent','paired_median_percent','a_p95_ns','b_p95_ns','p95_delta_percent','a_max_ns','b_max_ns','max_delta_percent','wins_b'])
for p in map(Path,sys.argv[1:]):
 rows=list(csv.DictReader(p.open()));g={}
 for r in rows:g.setdefault((r['case'],r['work']),{}).setdefault(int(r['group']),[]).append(r)
 assert len(g)==13
 for (case,work),gg in g.items():
  assert len(gg)==24 and set(gg)==set(range(24));orders=[]
  for rr in gg.values():
   assert len(rr)==4 and len({r['order'] for r in rr})==1 and ''.join(r['variant'] for r in rr)==rr[0]['order']
   assert len({(r['repetitions'],r['sections'],r['digest']) for r in rr})==1;orders.append(rr[0]['order'])
  assert len(set(orders))==24 and all(set(o)==set('ATDF') for o in orders)
  assert len({(r['sections'],r['repetitions'],r['digest']) for rs in gg.values() for r in rs})==1
  den=int(gg[0][0]['repetitions'])
  for a,b in [('A','T'),('A','D'),('A','F'),('T','F'),('D','F')]:
   for metric in ('cpu','wall'):
    pairs=[({r['variant']:int(r[metric+'_ns'])/den for r in rr}) for rr in gg.values()]
    aa=[x[a] for x in pairs];bb=[x[b] for x in pairs];assert min(aa+bb)>0
    ma,mb=st.median(aa),st.median(bb);p95=lambda x:sorted(x)[math.ceil(.95*len(x))-1];pa,pb=p95(aa),p95(bb);xa,xb=max(aa),max(bb)
    out.writerow([p.stem,case,work,f'{a}_{b}',metric,'operation',24,*[f'{x:.3f}' for x in [ma,mb,(mb/ma-1)*100,st.median([(y/x-1)*100 for x,y in zip(aa,bb)]),pa,pb,(pb/pa-1)*100,xa,xb,(xb/xa-1)*100]],sum(y<x for x,y in zip(aa,bb))])
