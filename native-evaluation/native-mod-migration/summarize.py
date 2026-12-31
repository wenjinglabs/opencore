#!/usr/bin/env python3
"""Validate paired migration records and source-scoped requested memory."""
import csv,json,statistics,re
from collections import Counter
from fractions import Fraction
from pathlib import Path
R=Path(__file__).resolve().parent/'results';CASES={'small':(32,147,1),'medium':(256,1139,4),'max':(1024,4211,8)};MODES=('local_items','random_items','random_states','mixed');P=('sorted','direct')
def rows(n):
 with (R/n).open() as f:return list(csv.DictReader(f))
def dec(x):return round(float(x),6)
def stats(a,b):
 assert len(a)==len(b)==12 and all(b);z=[Fraction(100*(x-y),y) for x,y in zip(a,b)]
 return dict(direct_median_ns=dec(statistics.median(a)),sorted_median_ns=dec(statistics.median(b)),paired_median_change_pct=dec(statistics.median(z)),paired_max_change_pct=dec(max(z)),direct_p95_nearest_rank_ns=max(a),sorted_p95_nearest_rank_ns=max(b),wins=sum(x<y for x,y in zip(a,b)),ties=sum(x==y for x,y in zip(a,b)))
def pair(rows,case,fields):
 assert len(rows)==24;groups={p:[] for p in P};order=Counter();expected=None
 for g in range(12):
  rr=[x for x in rows if int(x['group'])==g];assert len(rr)==2 and all(x['case']==case for x in rr);label=rr[0]['order'];order[label]+=1;assert [x['path'] for x in rr]==list(P if label=='AB' else reversed(P));assert label in ('AB','BA')
  for x in rr:
   assert x['order']==label;groups[x['path']].append(x);v=tuple(x[k] for k in fields);expected=expected or v;assert expected==v
 assert order=={'AB':6,'BA':6};return groups

def main():
 ar=rows('alloc.csv');assert len(ar)==18;mem={(x['case'],x['path'],x['operation']):x for x in ar};assert len(mem)==18
 out={'lookup':{},'build':{},'inventory':{},'section':{},'memory':{},'identity':{},'note':'Thread CPU/wall paired medians; P95 nearest rank=max of12. Requested heap not whole RSS. Plan construction includes canonical validation; inventory and section operation peaks are additional over already-retained plan.'};fp={}
 for case,(ni,ns,pk) in CASES.items():
  out['memory'][case]={}
  for p in P:
   out['memory'][case][p]={}
   for op in ('plan','inventory','section'):
    x=mem[case,p,op];assert (int(x['items']),int(x['states']))==(ni,ns);v={k:int(x[k]) for k in ('retained_requested','peak_requested','allocs','reallocs','after_lookup_or_commit_requested','net_after_drop','lookup_allocs','lookup_reallocs')};assert v['net_after_drop']==v['lookup_allocs']==v['lookup_reallocs']==0 and v['peak_requested']>=v['retained_requested'];out['memory'][case][p][op]=v
    if op=='plan':assert v['retained_requested']==(6 if p=='sorted' else 4)*(ni+ns)==v['after_lookup_or_commit_requested']
    if op=='inventory':assert v['retained_requested']==600 and v['peak_requested']==900 and v['after_lookup_or_commit_requested']==0
    if op=='section':assert v['retained_requested']==8248==v['after_lookup_or_commit_requested']
 for cpu in (5,8):
  for op in ('lookup','build','inventory','section'):
   raw=rows(f'{op}{cpu}.csv');assert len(raw)==(288 if op=='lookup' else 72)
   for case,(ni,ns,pk) in CASES.items():
    if op=='lookup':
     for mode in MODES:
      q=[x for x in raw if x['case']==case and x['mode']==mode];g=pair(q,case,('item_rows','state_rows','queries','mapped','unmapped','digest','plan_fp'))
      for p in P:
       for x in g[p]:
        assert (int(x['item_rows']),int(x['state_rows']),int(x['queries']))==(ni,ns,100000);assert int(x['mapped'])+int(x['unmapped'])<=100000;assert x['backing_bytes']==mem[case,p,'plan']['retained_requested'];assert fp.setdefault(case,x['plan_fp'])==x['plan_fp'] and re.fullmatch(r'[a-f0-9]{64}',x['plan_fp'])
      key=f'cpu{cpu}/{case}/{mode}';out['lookup'][key]={clock:stats([int(x[f'{clock}_ns']) for x in g['direct']],[int(x[f'{clock}_ns']) for x in g['sorted']]) for clock in ('cpu','wall')};out['lookup'][key]['mapped']=int(g['direct'][0]['mapped']);out['lookup'][key]['unmapped']=int(g['direct'][0]['unmapped'])
    else:
     q=[x for x in raw if x['case']==case];fields={'build':('item_rows','state_rows','plan_fp','item_mapped','item_missing','item_changed','state_mapped','state_missing'),'inventory':('transactions','slots','occupied','rewritten','items','source_bytes','target_bytes','plan_fp','digest'),'section':('sections','cells','rewritten','source_bytes','target_bytes','plan_fp','digest')}[op];g=pair(q,case,fields)
     for p in P:
      for x in g[p]:
       assert fp.setdefault(case,x['plan_fp'])==x['plan_fp']
       if op=='build':assert (int(x['item_rows']),int(x['state_rows']))==(ni,ns);assert int(x['item_mapped'])+int(x['item_missing'])+int(x['item_changed'])==ni;assert int(x['item_missing'])==pk and int(x['state_missing'])==pk and int(x['state_mapped'])+pk==ns;assert x['backing_bytes']==mem[case,p,'plan']['retained_requested']
       if op=='inventory':assert int(x['transactions'])==128 and int(x['slots'])==8192 and int(x['source_bytes'])==int(x['target_bytes'])==38400 and int(x['rewritten'])<=int(x['occupied'])<=8192
       if op=='section':assert int(x['sections'])==8 and int(x['cells'])==32768 and int(x['rewritten'])<=32768 and int(x['source_bytes'])==int(x['target_bytes'])==65984
     o=out[op][f'cpu{cpu}/{case}']={}
     for clock in ('cpu','wall'):
      if op=='inventory':
       for phase in ('prepare','commit','total'):
        ps=('prepare','commit') if phase=='total' else (phase,);o[f'{phase}_{clock}']=stats([sum(int(x[f'{p}_{clock}_ns']) for p in ps) for x in g['direct']],[sum(int(x[f'{p}_{clock}_ns']) for p in ps) for x in g['sorted']])
      else:o[clock]=stats([int(x[f'{clock}_ns']) for x in g['direct']],[int(x[f'{clock}_ns']) for x in g['sorted']])
     o['work']={k:g['direct'][0][k] for k in fields}
 out['identity']=fp
 (R/'summary.json').write_text(json.dumps(out,indent=2)+'\n');print('PASS 1008 timed rows /504 paired groups,18 actual allocator rows, exact plan scopes/work/transaction digests')
 for case in CASES:
  print(case,'memory',out['memory'][case]['sorted']['plan'],out['memory'][case]['direct']['plan'])
  for cpu in (5,8):
   for mode in MODES:
    s=out['lookup'][f'cpu{cpu}/{case}/{mode}']['cpu'];print(cpu,mode,s['paired_median_change_pct'],s['wins'],s['paired_max_change_pct'],s['direct_median_ns']/1e5,s['sorted_median_ns']/1e5)
   for op in ('build','inventory','section'):
    s=out[op][f'cpu{cpu}/{case}']['total_cpu' if op=='inventory' else 'cpu'];print(cpu,op,s['paired_median_change_pct'],s['wins'],s['paired_max_change_pct'],s['direct_median_ns']/1000,s['sorted_median_ns']/1000)
if __name__=='__main__':main()
