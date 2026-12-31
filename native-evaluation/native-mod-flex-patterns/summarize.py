#!/usr/bin/env python3
"""Exact paired expanded/compact registry lookup and compiler backing."""
import csv,json,statistics,re
from collections import Counter
from fractions import Fraction
from pathlib import Path
R=Path(__file__).resolve().parent/'results'
CASES={'single1':(1,14,2),'asym8':(8,130,10),'single64':(64,834,66),'asym48':(48,770,50),'mixed36':(36,314,38),'exact3x3_48':(48,50,50)}
PATHS=('expanded','compact');EQ=('logical_flex','expanded_recipes','logical_total','queries','hits','digest','authority_fp','logical_fp')
def read(n):
 with (R/n).open() as f:return list(csv.DictReader(f))
def dec(v):return round(float(v),6)
def stats(a,b):
 assert len(a)==len(b)==12 and all(b);z=[Fraction((x-y)*100,y) for x,y in zip(a,b)]
 return dict(compact_median_ns=dec(statistics.median(a)),expanded_median_ns=dec(statistics.median(b)),paired_median_change_pct=dec(statistics.median(z)),paired_max_change_pct=dec(max(z)),compact_p95_nearest_rank_ns=max(a),expanded_p95_nearest_rank_ns=max(b),wins=sum(x<y for x,y in zip(a,b)),ties=sum(x==y for x,y in zip(a,b)))
def main():
 ar=read('alloc.csv');assert len(ar)==12;mem={(x['case'],x['path']):x for x in ar};assert len(mem)==12;out={'timing':{},'memory':{},'identity':{},'note':'Thread CPU/wall, paired percent, nearest-rank P95=max of12. Requested allocation counts include full two-mode validation peak; not RSS. Pack and caller inputs excluded.'};stable={}
 for case,(logical,total,ltotal) in CASES.items():
  out['memory'][case]={}
  for p in PATHS:
   x=mem[case,p];assert int(x['logical_flex'])==logical and int(x['expanded_recipes'])==total
   m={k:int(x[k]) for k in ('exact_registry_bytes','logical_names_bytes','logical_records_bytes','mapping_or_normal_index_bytes','retained_requested','compile_peak_requested','compile_allocs','compile_reallocs')}
   assert sum(m[k] for k in ('exact_registry_bytes','logical_names_bytes','logical_records_bytes','mapping_or_normal_index_bytes'))==m['retained_requested']<=m['compile_peak_requested']
   assert int(x['lookup_allocs'])==int(x['lookup_reallocs'])==int(x['net_after_drop'])==0;out['memory'][case][p]=m
  a,b=out['memory'][case]['expanded'],out['memory'][case]['compact'];assert a['compile_peak_requested']==b['compile_peak_requested'] and a['compile_allocs']==b['compile_allocs'] and a['compile_reallocs']==b['compile_reallocs'];out['memory'][case]['compact_retained_change_pct']=dec(Fraction(100*(b['retained_requested']-a['retained_requested']),a['retained_requested']))
 for cpu in (5,8):
  raw=read(f'host{cpu}.csv');assert len(raw)==576
  for case,(logical,total,ltotal) in CASES.items():
   for look,n in [('scan',4096),('indexed',20000)]:
    for work in ('local','mixed'):
     rr=[x for x in raw if x['case']==case and x['lookup']==look and x['workload']==work];assert len(rr)==24;data={p:[] for p in PATHS};orders=Counter();hits=n if work=='local' else n-sum(i%3==0 and i%7!=0 for i in range(n))
     for g in range(12):
      grp=[x for x in rr if int(x['group'])==g];assert len(grp)==2;label=grp[0]['order'];orders[label]+=1;assert [x['path'] for x in grp]==list(PATHS if label=='AB' else reversed(PATHS));assert label in ('AB','BA')
      for x in grp:
       assert x['order']==label;p=x['path'];data[p].append(x);v=tuple(x[k] for k in EQ);assert stable.setdefault((case,look,work),v)==v
       assert (int(x['logical_flex']),int(x['expanded_recipes']),int(x['logical_total']),int(x['queries']),int(x['hits']))==(logical,total,ltotal,n,hits)
       assert x['retained_backing']==mem[case,p]['retained_requested']
       a,b=x['authority_fp'],x['logical_fp'];assert a!=b and all(re.fullmatch(r'[0-9a-f]{64}',i) for i in (a,b));assert out['identity'].setdefault(case,{'authority':a,'logical':b})=={'authority':a,'logical':b}
     assert orders=={'AB':6,'BA':6};out['timing'][f'cpu{cpu}/{case}/{look}/{work}']={c:stats([int(x[f'{c}_ns']) for x in data['compact']],[int(x[f'{c}_ns']) for x in data['expanded']]) for c in ('cpu','wall')}
 (R/'summary.json').write_text(json.dumps(out,indent=2)+'\n');print('PASS 1152 timing rows/576 pairs, 12 requested compiler+retained allocator rows, exact authority/logical fp/queries/digest')
 for case in CASES:
  m=out['memory'][case];print(case,'retained',m['expanded']['retained_requested'],m['compact']['retained_requested'],m['compact_retained_change_pct'],'peak',m['compact']['compile_peak_requested'])
  for cpu in (5,8):
   for look in ('scan','indexed'):
    for work in ('local','mixed'):
     s=out['timing'][f'cpu{cpu}/{case}/{look}/{work}']['cpu'];print(cpu,look,work,s['paired_median_change_pct'],s['wins'],s['paired_max_change_pct'],s['compact_median_ns']/1000,s['expanded_median_ns']/1000)
if __name__=='__main__':main()
