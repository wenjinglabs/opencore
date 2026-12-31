#!/usr/bin/env python3
"""Validate matched host scan/frontier records and requested backing."""
import csv,json,statistics
from collections import Counter
from fractions import Fraction
from pathlib import Path
R=Path(__file__).resolve().parent/'results'
CASES={'tiny_line':(9,40,8),'sparse_line65536':(65536,16,8),'sparse_clusters262144':(262144,12,8),'idle_dense65536':(65536,6,16),'dense_log_sources32768':(32768,12,8),'dense_restate32768':(32768,8,2)}
PATHS=('scan','frontier');EQ=('cells','phases','edits','changed_edits','ticks','changes','digest');POLICY=('visited','evaluated','peak_pending','backing_bytes')
def read(n):
 with (R/n).open() as f:return list(csv.DictReader(f))
def dec(x):return round(float(x),6)
def stat(a,b):
 assert len(a)==len(b)==12 and all(b);z=[Fraction(100*(x-y),y) for x,y in zip(a,b)]
 return dict(frontier_median_ns=dec(statistics.median(a)),scan_median_ns=dec(statistics.median(b)),paired_median_change_pct=dec(statistics.median(z)),paired_max_change_pct=dec(max(z)),frontier_p95_nearest_rank_ns=max(a),scan_p95_nearest_rank_ns=max(b),wins=sum(x<y for x,y in zip(a,b)),ties=sum(x==y for x,y in zip(a,b)))
def main():
 a=read('alloc.csv');assert len(a)==12;mem={(x['case'],x['path']):x for x in a};assert len(mem)==12;out={'timing':{},'work':{},'memory':{},'note':'Host thread CPU/wall; paired median ratios. Nearest-rank P95 of12=max. Requested heap backing, not RSS.'};stable={}
 for case,(n,ph,tick) in CASES.items():
  out['memory'][case]={};words=(n+63)//64;summary=(words+63)//64
  for p in PATHS:
   m=mem[case,p];expected=2*n+(16*(words+summary) if p=='frontier' else 0)
   assert int(m['cells'])==n and int(m['requested'])==int(m['peak_requested'])==expected and int(m['initial_allocs'])==(6 if p=='frontier' else 2)
   assert int(m['edit_tick_allocs'])==int(m['edit_tick_reallocs'])==int(m['net_after_drop'])==0
   out['memory'][case][p]=expected
  assert mem[case,'scan']['digest']==mem[case,'frontier']['digest']
 for cpu in (5,8):
  raw=read(f'host{cpu}.csv');assert len(raw)==144
  for case,(n,ph,tick) in CASES.items():
   rows=[x for x in raw if x['case']==case];assert len(rows)==24;order=Counter();paths={p:[] for p in PATHS}
   for g in range(12):
    r=[x for x in rows if int(x['group'])==g];assert len(r)==2;label=r[0]['order'];order[label]+=1;assert [x['path'] for x in r]==list(PATHS if label=='AB' else reversed(PATHS))
    for x in r:
     p=x['path'];paths[p].append(x);assert x['order']==label;assert x['backing_bytes']==mem[case,p]['requested'] and x['digest']==mem[case,p]['digest']
     v=tuple(x[k] for k in EQ);pv=tuple(x[k] for k in POLICY);assert stable.setdefault((case,'common'),v)==v;assert stable.setdefault((case,p),pv)==pv
     assert int(x['cells'])==n and int(x['phases'])==ph and int(x['ticks'])==ph*tick
     assert int(x['changes'])<=int(x['evaluated'])<=int(x['visited'])<=n*ph*tick and int(x['peak_pending'])<=n and int(x['changed_edits'])<=int(x['edits'])
     if p=='scan':assert int(x['visited'])==n*ph*tick and int(x['peak_pending'])==0
   assert order=={'AB':6,'BA':6};out['work'][case]={p:{k:int(paths[p][0][k]) for k in ('visited','evaluated','peak_pending','changes','edits','changed_edits','ticks')} for p in PATHS}
   t=out['timing'][f'cpu{cpu}/{case}']={}
   for clock in ('cpu','wall'):
    for phase in ('edit','step','total'):
     ps=('edit','step') if phase=='total' else (phase,);aa=[sum(int(x[f'{k}_{clock}_ns']) for k in ps) for x in paths['frontier']];bb=[sum(int(x[f'{k}_{clock}_ns']) for k in ps) for x in paths['scan']];t[f'{phase}_{clock}']=stat(aa,bb)
 (R/'summary.json').write_text(json.dumps(out,indent=2)+'\n');print('PASS 288 timed rows /144 pairs,12 exact requested allocation rows')
 for case in CASES:
  print(case,'work',out['work'][case],'memory',out['memory'][case])
  for cpu in (5,8):
   t=out['timing'][f'cpu{cpu}/{case}'];print(cpu,[(p,t[p]['paired_median_change_pct'],t[p]['wins'],t[p]['paired_max_change_pct'],t[p]['frontier_median_ns']/1000,t[p]['scan_median_ns']/1000) for p in ('edit_cpu','step_cpu','total_cpu')])
if __name__=='__main__':main()
