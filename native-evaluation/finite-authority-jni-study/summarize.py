#!/usr/bin/env python3
import csv,statistics as st,sys
from pathlib import Path
out=csv.writer(sys.stdout,lineterminator='\n');out.writerow(['affinity','case','metric','operations','groups','a_median_per_op','f_median_per_op','median_delta_percent','paired_median_percent','a_p95_per_op','f_p95_per_op','p95_delta_percent','wins_f'])
for p in map(Path,sys.argv[1:]):
 g={}
 for r in csv.DictReader(p.open()):g.setdefault(r['case'],{}).setdefault(int(r['group']),[]).append(r)
 assert len(g)==9
 for case,gg in g.items():
  assert len(gg)==18 and set(gg)==set(range(18));orders=[]
  for rr in gg.values():
   assert len(rr)==2 and len({r['order']for r in rr})==1 and ''.join(r['variant']for r in rr)==rr[0]['order']
   assert len({tuple(r[k]for k in ('operations','digest','info','control','accepted','stale'))for r in rr})==1;orders.append(rr[0]['order'])
  assert sorted(orders)==['AF']*9+['FA']*9
  assert len({tuple(r[k]for k in ('operations','digest','info','control','accepted','stale'))for rr in gg.values()for r in rr})==1
  den=int(gg[0][0]['operations']);assert den==8192
  for metric,col in [('cpu','cpu_ns'),('wall','wall_ns'),('java_alloc','java_alloc_bytes')]:
   pairs=[{r['variant']:int(r[col])/den for r in rr}for rr in gg.values()]
   aa=[x['A']for x in pairs];ff=[x['F']for x in pairs];assert min(aa+ff)>=0
   ma,mf=st.median(aa),st.median(ff);pa,pf=max(aa),max(ff)
   # A stale/no-Info route may allocate zero (or tiny same-scope VM
   # instrumentation), don't fabricate ratio of zero.
   fmt=lambda v:'' if v is None else f'{v:.3f}'
   vals=[ma,mf,(mf/ma-1)*100 if ma else None,st.median([(y/x-1)*100 for x,y in zip(aa,ff)])if min(aa)>0 else None,pa,pf,(pf/pa-1)*100 if pa else None]
   out.writerow([p.stem,case,metric,den,18,*map(fmt,vals),sum(y<x for x,y in zip(aa,ff))])
