#!/usr/bin/env python3
"""Strict paired host result and requested-byte checks for 3D actual payload owner."""
from collections import Counter
from fractions import Fraction
from pathlib import Path
import csv,json,statistics
R=Path(__file__).resolve().parent/'results';SHAPES=((1,1),(1,8),(3,8));LOOK=('local','vertical_seam','random_hits','mixed_miss');MOVES=('vertical','horizontal','diagonal','teleport');P=('map','stamped','direct');P2=dict(zip('ABC',P));MOVE_SHAPES=((1,2),(3,8))
def rows(n):
 with (R/n).open() as f:return list(csv.DictReader(f))
def num(x):return round(float(x),6)
def q(a,b):
 assert len(a)==len(b)==12 and all(b)
 d=[Fraction(100*(x-y),y) for x,y in zip(a,b)]
 return dict(new_median_ns=num(statistics.median(a)),old_median_ns=num(statistics.median(b)),new_p95_ns=max(a),old_p95_ns=max(b),paired_median_change_pct=num(statistics.median(d)),paired_max_change_pct=num(max(d)),wins=sum(x<y for x,y in zip(a,b)),ties=sum(x==y for x,y in zip(a,b)))
def main():
 out={'lookup':{},'moves':{},'note':'CPU ns and wall ns, paired within same groups; nearest rank P95=max of 12. Requested heap bytes not RSS; map only borrowed cells index, not owning planner.'};alloc=rows('alloc.csv');assert len(alloc)==14
 a={(x['mode'],int(x['radius']),int(x['height'])):x for x in alloc};assert len(a)==len(alloc)
 for x in alloc:
  assert int(x['net_after_drop'])==0 and int(x['live_requested'])<=int(x['peak_requested']);n=(2*int(x['radius'])+1)**2*int(x['height']);assert int(x['resident'])==n
  assert int(x['live_requested'])==int(x['metadata_bytes'])+int(x['payload_bytes'])
  if x['mode']=='borrowed_map':assert int(x['payload_bytes'])==0
  else:
   assert int(x['payload_bytes'])==8192*n and int(x['metadata_bytes'])==80*n and int(x['reallocs'])==0
   assert int(x['peak_requested'])<=int(x['peak_reserved_payload'])+int(x['peak_metadata'])
 for cpu in (5,8):
  rr=rows(f'lookup{cpu}.csv');assert len(rr)==432
  for r,h in SHAPES:
   n=(2*r+1)**2*h;m=a['initial',r,h]
   for mode in LOOK:
    rs=[x for x in rr if (int(x['radius']),int(x['height']))==(r,h) and x['mode']==mode];assert len(rs)==36;data={p:[] for p in P};o=Counter();pos=Counter();expected=None
    for g in range(12):
     grp=[x for x in rs if int(x['group'])==g];assert len(grp)==3
     order=grp[0]['order'];o[order]+=1;assert [x['path'] for x in grp]==[P2[z] for z in order]
     for i,x in enumerate(grp):
      assert x['order']==order;pos[x['path'],i]+=1;data[x['path']].append(x);v=tuple(x[k] for k in ('queries','hits','digest','resident','metadata_bytes','payload_bytes'));expected=expected or v;assert v==expected
      assert int(x['queries'])==100000 and int(x['resident'])==n;assert x['metadata_bytes']==m['metadata_bytes'] and x['payload_bytes']==m['payload_bytes']
      if mode in ('local','random_hits'):assert int(x['hits'])==100000
      if mode=='mixed_miss':assert int(x['hits'])==66666
      if mode=='vertical_seam':assert int(x['hits'])==(50000 if h==1 else 87500)
    assert len(o)==6 and set(o.values())=={2} and len(pos)==9 and set(pos.values())=={4}
    key=f'cpu{cpu}/r{r}h{h}/{mode}';out['lookup'][key]={}
    for base in ('map','stamped'):
     out['lookup'][key][base]={clock:q([int(x[f'{clock}_ns']) for x in data['direct']],[int(x[f'{clock}_ns']) for x in data[base]]) for clock in ('cpu','wall')}
  rr=rows(f'move{cpu}.csv');assert len(rr)==96
  for r,h in MOVE_SHAPES:
   n=(2*r+1)**2*h
   for mode in MOVES:
    rs=[x for x in rr if (int(x['radius']),int(x['height']))==(r,h) and x['mode']==mode];assert len(rs)==12 and [int(x['group']) for x in rs]==list(range(12))
    side=2*r+1;incoming={'vertical':side*side,'horizontal':side*h,'diagonal':n-(side-1)**2*(h-1),'teleport':n}[mode];m=a[mode,r,h]
    eq=('resident','moves','loaded','wire_bytes','digest','peak_retained','peak_reserved','peak_reserved_count','metadata_bytes','peak_metadata')
    assert all(tuple(x[k] for k in eq)==tuple(rs[0][k] for k in eq) for x in rs)
    for x in rs:
     assert int(x['moves'])==8 and int(x['resident'])==n and int(x['loaded'])==8*incoming
     assert int(x['peak_retained'])==(n+incoming)*8192 and int(x['peak_reserved'])==(n+incoming)*8192+8252 and int(x['peak_reserved_count'])==n+incoming+1
     assert x['peak_retained']==m['peak_retained_payload'] and x['peak_reserved']==m['peak_reserved_payload'] and x['metadata_bytes']==m['metadata_bytes'] and x['peak_metadata']==m['peak_metadata']
    data={k:rs[0][k] for k in eq};data['metrics']={}
    for clock in ('cpu','wall'):
     for phase in ('begin','stage','commit','total'):
      a2=[sum(int(x[f'{p}_{clock}_ns']) for p in (('begin','stage','commit') if phase=='total' else (phase,))) for x in rs]
      data['metrics'][f'{phase}_{clock}']={'median_ns':num(statistics.median(a2)),'p95_ns':max(a2)}
    out['moves'][f'cpu{cpu}/r{r}h{h}/{mode}']=data
 (R/'summary.json').write_text(json.dumps(out,indent=2)+'\n')
 print('PASS 864 lookup rows/288 balanced groups + 192 move rows +14 allocation rows')
 for r,h in SHAPES:
  for mode in LOOK:
   vals=[]
   for cpu in (5,8):
    d=out['lookup'][f'cpu{cpu}/r{r}h{h}/{mode}'];vals.append([(d[p]['cpu']['paired_median_change_pct'],d[p]['cpu']['wins'],d[p]['cpu']['paired_max_change_pct'],d[p]['cpu']['new_median_ns']/100000,d[p]['cpu']['old_median_ns']/100000) for p in ('map','stamped')])
   print(r,h,mode,vals)
 for r,h in MOVE_SHAPES:
  for mode in MOVES:
   print(r,h,mode,[(out['moves'][f'cpu{cpu}/r{r}h{h}/{mode}']['metrics']['total_cpu']['median_ns']/8e6,out['moves'][f'cpu{cpu}/r{r}h{h}/{mode}']['metrics']['stage_cpu']['median_ns']/8e6) for cpu in (5,8)])
if __name__=='__main__':main()
