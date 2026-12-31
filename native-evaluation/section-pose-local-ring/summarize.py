#!/usr/bin/env python3
"""Exact AB/BA, paired CPU/wall, count-only and requested allocation validation."""
import csv,json,re,statistics
from collections import Counter
from fractions import Fraction
from pathlib import Path
R=Path(__file__).resolve().parent/'results';PATH=('direct','ring')
RAW=('local_seam','same_section','random','outside_heavy')
MOTION=('idle_ground','walk_square','wall_jump','mixed','look_only')
RAY=('down_hit','mixed','outside')
def rows(n):
 with (R/n).open()as f:return list(csv.DictReader(f))
def dec(v):return round(float(v),6)
def stats(a,b):
 assert len(a)==len(b)==12 and all(a)and all(b);r=[Fraction(100*(x-y),y)for x,y in zip(a,b)]
 return {'direct_median_ns':dec(statistics.median(b)),'ring_median_ns':dec(statistics.median(a)),'direct_p95_nearest_rank_ns':max(b),'ring_p95_nearest_rank_ns':max(a),'paired_median_change_pct':dec(statistics.median(r)),'paired_max_change_pct':dec(max(r)),'wins':sum(x<y for x,y in zip(a,b)),'ties':sum(x==y for x,y in zip(a,b))}
def main():
 out={'raw':{},'motion':{},'ray':{},'counts':{},'memory':{},'note':'12 balanced AB/BA groups, thread CPU and wall. Count-only build separate. P95 nearest-rank max of 12 complete route sums, not frame times. Requested allocation not RSS.'}
 stable={};size={}
 for cpu in (5,8):
  for op,modes,count in [('raw',RAW,200000),('motion',MOTION,30000),('ray',RAY,50000)]:
   raw=rows(f'{op}{cpu}.csv');shapes=('r1h2','r3h8')if op=='raw'else('r1h2',)
   assert len(raw)==24*len(modes)*len(shapes)
   for shape in shapes:
    for mode in modes:
     q=[x for x in raw if (x['shape'],x['mode'])==(shape,mode)];assert len(q)==24
     order=Counter();g={p:[]for p in PATH}
     for i in range(12):
      rr=[x for x in q if int(x['group'])==i];assert len(rr)==2;tag=rr[0]['order'];assert all(x['order']==tag for x in rr);order[tag]+=1
      assert tag in ('AB','BA')and [x['path']for x in rr]==list(PATH if tag=='AB'else reversed(PATH))
      for x in rr:
       p=x['path'];g[p].append(x);v=(x['operations'],x['known_or_hits'],x['digest']);assert stable.setdefault((op,shape,mode),v)==v
       assert int(x['operations'])==count and 0<=int(x['known_or_hits'])<=count and re.fullmatch(r'[a-f0-9]{16}',x['digest'])
       if op=='motion':assert int(x['known_or_hits'])==0 # no hit counting in motion rows
       if op=='raw'and mode!='outside_heavy':assert int(x['known_or_hits'])==count
       if op=='ray'and mode=='outside':assert int(x['known_or_hits'])==0
       b=(int(x['sidecar_bytes']),int(x['session_extra_bytes']));assert size.setdefault(p,b)==b
       assert b==((0,0)if p=='direct'else(96,96))
     assert order=={'AB':6,'BA':6}
     out[op][f'cpu{cpu}/{shape}/{mode}']={clock:stats([int(x[f'{clock}_ns'])for x in g['ring']],[int(x[f'{clock}_ns'])for x in g['direct']])for clock in('cpu','wall')}
     out[op][f'cpu{cpu}/{shape}/{mode}']['work']={k:g['ring'][0][k]for k in('operations','known_or_hits','digest')}
 counts=rows('counts.csv');assert len(counts)==16;seen={}
 for x in counts:
  op,mode,p=x['operation'],x['mode'],x['path'];assert op in ('motion','ray')and mode in (MOTION if op=='motion'else RAY) and p in PATH
  assert (op,mode,p)not in seen;seen[op,mode,p]=True
  w=stable[op,'r1h2',mode];assert x['operations']==w[0]and x['digest']==w[2]
  assert (int(x['sidecar_bytes']),int(x['session_extra_bytes']))==size[p]
  n,v,o=[int(x[k])for k in('raw_calls','in_bounds','outside')];assert n==v+o
  if op=='motion'and mode=='look_only':assert n==v==0
  if op=='ray'and mode=='outside':assert n==50000 and v==0
  out['counts'].setdefault(f'{op}/{mode}',{'raw_calls':n,'in_bounds':v,'outside':o})
  assert out['counts'][f'{op}/{mode}']=={'raw_calls':n,'in_bounds':v,'outside':o}
 data=rows('alloc.csv');assert len(data)==22;seen=set()
 for x in data:
  op,shape,mode,p=[x[k]for k in('operation','shape','mode','path')];assert (op,shape,mode,p)not in seen;seen.add((op,shape,mode,p))
  assert all(int(x[k])==0 for k in('allocs','reallocs','peak_requested','net_requested'))
  assert (int(x['sidecar_bytes']),int(x['session_extra_bytes']))==size[p]
  if op=='map_build':assert shape in ('r1h2','r3h8')and mode=='geometry'and p=='ring'and int(x['operations'])==1
  else:assert stable[op,shape,mode][0]==x['operations']
 out['memory']={'map_inline_bytes':size['ring'][0],'session_inline_difference_bytes':size['ring'][1],'count_note':'Same map is contained in session; not two allocations or double charge. All 22 actual allocation rows zero (preexisting owner/queries excluded).'}
 (R/'summary.json').write_text(json.dumps(out,indent=2)+'\n')
 print('PASS 768 timed rows /384 AB pairs,64 CPU/wall stats,16 count-only rows/22 zero-allocation rows exact')
 for op in ('raw','motion','ray'):
  for key,info in out[op].items():
   st=info['cpu'];n=int(info['work']['operations']);print(op,key,st['paired_median_change_pct'],st['wins'],st['paired_max_change_pct'],'ns/op',st['direct_median_ns']/n,st['ring_median_ns']/n)
if __name__=='__main__':main()
