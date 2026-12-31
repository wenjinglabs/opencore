#!/usr/bin/env python3
"""Validate exact matched STQ1 snapshot/restore, summarize paired host timings."""
from collections import Counter
from fractions import Fraction
from pathlib import Path
import csv,json,statistics
R=Path(__file__).resolve().parent/'results'
CASES={'empty':0,'small_near32':32,'dense_near16384':16384,'far_random4096':4096,'churn_retained64':64,'entropy_hi_serial4096':4096,'near_max512':512}
PATHS=('fixed','compact','smallest');P=dict(zip('ABC',PATHS));EQ=('events','source_highwater','source_vector_bytes','new_vector_bytes','new_index_logical_bytes','digest','trace_digest')
def read(name):
 with (R/name).open() as f:return list(csv.DictReader(f))
def dec(x):return round(float(x),6)
def stats(a,b):
 assert len(a)==len(b)==12 and all(b);r=[Fraction(100*(x-y),y) for x,y in zip(a,b)]
 return dict(candidate_median_ns=dec(statistics.median(a)),fixed_median_ns=dec(statistics.median(b)),candidate_p95_nearest_rank_ns=max(a),fixed_p95_nearest_rank_ns=max(b),paired_median_change_pct=dec(statistics.median(r)),paired_max_change_pct=dec(max(r)),wins=sum(x<y for x,y in zip(a,b)),ties=sum(x==y for x,y in zip(a,b)))
def main():
 out={'timing':{},'storage':{},'note':'Host thread CPU and wall; paired percent changes, nearest-rank P95 of 12 is max. Old source+wire+new requested peak separately counted, not RSS.'};ra=read('alloc.csv');assert len(ra)==21;mem={(x['case'],x['path']):x for x in ra}
 assert len(mem)==21
 for case,n in CASES.items():
  out['storage'][case]={};old=None;restored=None
  for p in PATHS:
   x=mem[case,p];assert int(x['events'])==n and int(x['source_highwater'])==(16384 if case=='churn_retained64' else n)
   o=int(x['old_requested']);t=int(x['restored_requested']);w=int(x['wire_backing']);old=o if old is None else old;restored=t if restored is None else restored
   assert old==o and restored==t and int(x['setup_peak'])>=o and int(x['wire_bytes'])==w and int(x['encode_peak'])==o+w and int(x['restore_peak'])==o+w+t==int(x['with_both_and_wire'])
   assert int(x['encode_allocs'])==1 and int(x['encode_reallocs'])==int(x['restore_reallocs'])==int(x['net_after_drop'])==0
   if p=='fixed':assert x['wire']=='fixed' and w==56+26*n
   if p=='compact':assert x['wire']=='compact' and 56+4*n<=w<=56+33*n
   if p=='smallest':
    a,b=(int(mem[case,k]['wire_bytes']) for k in ('fixed','compact'));assert w==min(a,b) and x['wire']==('compact' if b<a else 'fixed')
   out['storage'][case][p]={k:int(x[k]) for k in ('old_requested','restored_requested','setup_peak','wire_bytes','encode_peak','restore_peak','restore_allocs')}
   out['storage'][case][p]['wire']=x['wire']
  f=out['storage'][case]['fixed']['wire_bytes'];c=out['storage'][case]['compact']['wire_bytes'];out['storage'][case]['compact_change_pct']=dec(Fraction(100*(c-f),f))
 stable={}
 for cpu in (5,8):
  raw=read(f'host{cpu}.csv');assert len(raw)==252
  for case,n in CASES.items():
   rr=[x for x in raw if x['case']==case];assert len(rr)==36;data={p:[] for p in PATHS};orders=Counter();positions=Counter()
   for g in range(12):
    grp=[x for x in rr if int(x['group'])==g];assert len(grp)==3;order=grp[0]['order'];orders[order]+=1;assert [x['path'] for x in grp]==[P[k] for k in order]
    for i,x in enumerate(grp):
     assert x['order']==order;p=x['path'];positions[p,i]+=1;data[p].append(x);eq=tuple(x[k] for k in EQ);assert stable.setdefault(case,eq)==eq
     for k in ('events','source_highwater','wire','wire_bytes','wire_backing'):assert x[k]==mem[case,p][k]
     assert int(x['events'])==n and int(x['new_vector_bytes'])==52*n and int(x['new_index_logical_bytes'])==12*n
   assert len(orders)==6 and set(orders.values())=={2} and len(positions)==9 and set(positions.values())=={4}
   out['timing'][f'cpu{cpu}/{case}']=result={}
   for p in ('compact','smallest'):
    result[p]={}
    for phase in ('encode','restore','total'):
     phases=('encode','restore') if phase=='total' else (phase,)
     for clock in ('cpu','wall'):
      aa=[sum(int(x[f'{ph}_{clock}_ns']) for ph in phases) for x in data[p]];bb=[sum(int(x[f'{ph}_{clock}_ns']) for ph in phases) for x in data['fixed']];result[p][f'{phase}_{clock}']=stats(aa,bb)
 (R/'summary.json').write_text(json.dumps(out,indent=2)+'\n');print('PASS: 504 timing rows /168 balanced groups + 21 requested allocator rows')
 for case in CASES:
  s=out['storage'][case];print(case,'wire',s['fixed']['wire_bytes'],s['compact']['wire_bytes'],s['smallest']['wire'],s['compact_change_pct'],'old/new/combined',s['fixed']['old_requested'],s['fixed']['restored_requested'],s['fixed']['restore_peak'],s['compact']['restore_peak'])
  for cpu in (5,8):
   a=out['timing'][f'cpu{cpu}/{case}'];print(cpu,{p:[(k,a[p][k]['paired_median_change_pct'],a[p][k]['wins'],a[p][k]['candidate_median_ns']/1000,a[p][k]['fixed_median_ns']/1000,a[p][k]['paired_max_change_pct']) for k in ['encode_cpu','restore_cpu','total_cpu']] for p in ('compact','smallest')})
if __name__=='__main__':main()
