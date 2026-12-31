#!/usr/bin/env python3
"""Exact matched due-batch synthetic host results with balanced all-pair order."""
import csv,json,statistics
from collections import Counter
from fractions import Fraction
from pathlib import Path
R=Path(__file__).resolve().parent/'results'
CASES={'tiny_all64':(64,64,64,64),'idle16384':(16384,16384,0,512),'sparse1':(16384,16384,1,512),'sparse64':(16384,16384,64,512),'quarter4096':(16384,16384,4096,4096),'dense90pct':(16384,16384,14746,16384),'all_ordered':(16384,16384,16384,16384),'all_shuffled':(16384,16384,16384,16384),'split256':(16384,16384,16384,256),'churn64':(16384,64,64,64)}
P=('direct','buffered','scan','adaptive');LETTERS=dict(zip('ABCD',P));COMMON=('inserted','live','due','digest','old_vector_bytes','retained_vector_bytes','retained_key_logical');SPEC=('out_cap','buffer_bytes','calls','bulk','inspected','heap_scanned')
def read(name):
 with (R/name).open() as f:return list(csv.DictReader(f))
def dec(x):return round(float(x),6)
def stat(a,b):
 assert len(a)==len(b)==12 and all(b);z=[Fraction((x-y)*100,y) for x,y in zip(a,b)]
 return dict(candidate_median_ns=dec(statistics.median(a)),baseline_median_ns=dec(statistics.median(b)),paired_median_change_pct=dec(statistics.median(z)),paired_max_change_pct=dec(max(z)),candidate_p95_nearest_rank_ns=max(a),baseline_p95_nearest_rank_ns=max(b),wins=sum(x<y for x,y in zip(a,b)),ties=sum(x==y for x,y in zip(a,b)))
def main():
 alloc=read('alloc.csv');assert len(alloc)==40;mem={(x['case'],x['path']):x for x in alloc};assert len(mem)==40;out={'timings':{},'memory':{},'note':'Host synthetic queue extraction plus ordered consumer, requested heap only, paired percent changes; P95=max of 12.'};fixed={}
 for case,(inserted,live,due,cap) in CASES.items():
  out['memory'][case]={}
  for p in P:
   a=mem[case,p];b=int(a['buffer_requested']);old=int(a['old_requested']);assert int(a['setup_peak'])>=old
   assert b==(0 if p=='direct' else cap*32) and int(a['before_run'])==old+b==int(a['run_peak']);assert int(a['after_run'])==int(a['retained_queue'])+b<=old+b
   assert int(a['run_allocs'])==int(a['run_reallocs'])==int(a['net_after_drop'])==0
   assert old==int(mem[case,'direct']['old_requested']) and a['digest']==mem[case,'direct']['digest']
   out['memory'][case][p]={k:int(a[k]) for k in ('old_requested','setup_peak','buffer_requested','run_peak','after_run','retained_queue')}
  for cpu in (5,8):
   rr=[x for x in read(f'host{cpu}.csv') if x['case']==case];assert len(rr)==48;orders=Counter();pos=Counter();pairs=Counter();data={p:[] for p in P}
   for g in range(12):
    grp=[x for x in rr if int(x['group'])==g];assert len(grp)==4;label=grp[0]['order'];orders[label]+=1;assert [x['path'] for x in grp]==[LETTERS[k] for k in label]
    for i,x in enumerate(grp):
     p=x['path'];assert x['order']==label;pos[p,i]+=1;data[p].append(x)
     for after in grp[i+1:]:pairs[p,after['path']]+=1
     assert (int(x['inserted']),int(x['live']),int(x['due']))==(inserted,live,due);assert x['digest']==mem[case,p]['digest'];assert x['buffer_bytes']==mem[case,p]['buffer_requested'];assert int(x['retained_key_logical'])==12*(live-due);assert x['old_vector_bytes']==x['retained_vector_bytes']==str(52*inserted)
     common=tuple(x[k] for k in COMMON);spec=tuple(x[k] for k in SPEC);assert fixed.setdefault((case,'common'),common)==common;assert fixed.setdefault((case,p),spec)==spec
     calls,bulk,ins,scan=(int(x[k]) for k in ('calls','bulk','inspected','heap_scanned'));out_cap=int(x['out_cap']);assert out_cap==(0 if p=='direct' else cap)
     if p=='direct':assert (calls,bulk,ins,scan)==(due+1,0,0,0)
     else:
      assert calls==(due+cap-1)//cap+1
      if not due or p=='buffered':assert (bulk,ins,scan)==(0,0,0)
      if p=='scan' and due:assert bulk==1 and scan==live-cap*((due-1)//cap)
      if p=='adaptive':
       fullfit=due!=0 and cap>=due and live>=256 and due>=max(128,(live+3)//4)
       if case=='split256':assert bulk==1 and scan==256
       elif fullfit:assert bulk==1 and scan==live
       else:assert bulk==0 and scan==0
   assert len(orders)==12 and set(orders.values())=={1} and len(pos)==16 and set(pos.values())=={3} and len(pairs)==12 and set(pairs.values())=={6}
   o=out['timings'][f'cpu{cpu}/{case}']={}
   for p in ('buffered','scan','adaptive'):
    o[p]={}
    for base in ('direct','buffered'):
     if p==base:continue
     o[p][base]={clock:stat([int(x[f'{clock}_ns']) for x in data[p]],[int(x[f'{clock}_ns']) for x in data[base]]) for clock in ('cpu','wall')}
 (R/'summary.json').write_text(json.dumps(out,indent=2)+'\n');print('PASS 960 timing rows /240 matched four-way groups; 40 requested allocation rows')
 for case in CASES:
  print(case)
  for cpu in (5,8):
   x=out['timings'][f'cpu{cpu}/{case}'];print(cpu,[(p,[(base,x[p][base]['cpu']['paired_median_change_pct'],x[p][base]['cpu']['wins'],x[p][base]['cpu']['paired_max_change_pct'],x[p][base]['cpu']['candidate_median_ns']/1000,x[p][base]['cpu']['baseline_median_ns']/1000) for base in x[p]])for p in x])
if __name__=='__main__':main()
