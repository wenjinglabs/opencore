#!/usr/bin/env python3
from pathlib import Path
import csv,statistics as st,math,sys
paths=[Path(x) for x in sys.argv[1:]]
assert len(paths)>=1
print('affinity,case,work,comparison,metric,unit,pairs,a_median_ns,b_median_ns,median_delta_percent,paired_median_percent,a_p95_ns,b_p95_ns,p95_delta_percent,wins_b')
for p in paths:
 rows=list(csv.DictReader(p.open()));groups={}
 for r in rows:groups.setdefault((r['case'],r['work'],r['comparison']),[]).append(r)
 assert len(groups)==(2 if p.stem.startswith("ui-open") else 30), (p,len(groups))
 for (case,work,comparison),rr in groups.items():
  assert len(rr)==16 and {r['order'] for r in rr}=={'AB','BA'} and sum(r['order']=='AB' for r in rr)==8 and {int(r['pair']) for r in rr}==set(range(16))
  assert len({r['exact_digest'] for r in rr})==1 and len({r['sections'] for r in rr})==1 and len({r['repetitions'] for r in rr})==1
  unit='section' if work=='raw' else 'operation';den=int(rr[0]['sections' if work=='raw' else 'repetitions'])
  def p95(x):return sorted(x)[math.ceil(.95*len(x))-1]
  for metric in ('cpu','wall'):
   a=[int(r[f'a_{metric}_ns'])/den for r in rr];b=[int(r[f'b_{metric}_ns'])/den for r in rr];assert min(a+b)>0
   ma,mb=st.median(a),st.median(b);pa,pb=p95(a),p95(b);pair=st.median([(y/x-1)*100 for x,y in zip(a,b)])
   print(f'{p.stem},{case},{work},{comparison},{metric},{unit},16,{ma:.3f},{mb:.3f},{(mb/ma-1)*100:.3f},{pair:.3f},{pa:.3f},{pb:.3f},{(pb/pa-1)*100:.3f},{sum(y<x for x,y in zip(a,b))}')
