#!/usr/bin/env python3
"""Check same full actual work/receipts/pixels and paired + frame tails."""
import csv,json,re,statistics,math
from fractions import Fraction
from collections import Counter
from pathlib import Path
R=Path(__file__).resolve().parent/'results';P=('direct','ring')
SIZES=((160,120),(512,512));MODES=('diagnostic','float_cache');PROFILES=('static','mixed','contact')
def rows(n):
 with (R/n).open()as f:return list(csv.DictReader(f))
def dec(v):return round(float(v),6)
def paired(a,b):
 assert len(a)==len(b)==8 and all(a)and all(b)
 ratios=[Fraction(100*(x-y),y) for x,y in zip(a,b)]
 return {'direct_median_ns_6frames':dec(statistics.median(b)),'ring_median_ns_6frames':dec(statistics.median(a)),'paired_median_change_pct':dec(statistics.median(ratios)),'paired_max_change_pct':dec(max(ratios)),'wins':sum(x<y for x,y in zip(a,b)),'ties':sum(x==y for x,y in zip(a,b))}
def tails(a):
 a=sorted(a);assert len(a)==48
 return {'median_ns':dec(statistics.median(a)),'p95_nearest_rank_ns':a[math.ceil(.95*len(a))-1],'p99_nearest_rank_ns':a[math.ceil(.99*len(a))-1],'max_ns':max(a)}
def main():
 out={'cases':{},'allocation':{},'counts':{},'note':'8 balanced six-frame AB/BA groups per affinity/case; paired ratios of complete group sums. Frame P95/P99 nearest rank on48 actual measured host full operations/arm/case (P99=max); not physical screen pacing. Pixel digest is post-group exact readback/pre-swap oracle, not each timed frame readback; all timed pose/ray/work/receipt digests compared per frame.'}
 stable={};g_pixels={};counts={p:Counter()for p in P};mem={}
 work_fields=('steps','looks','jumps','rays','hits','pose_digest','ray_digest','sequence','epoch','revision','actual_mode','sections','draws','cache_hits','rebuilds','upload_bytes','swap_sequence','color_bytes','pixel_digest','attachment_bytes','renderer_cpu_named','renderer_gpu_live','owner_payload_bytes','owner_metadata_bytes')
 for cpu in (5,8):
  raw=rows(f'host{cpu}.csv');assert len(raw)==1152
  for w,h in SIZES:
   for mode in MODES:
    for profile in PROFILES:
     q=[x for x in raw if(int(x['width']),int(x['height']),x['requested_mode'],x['profile'])==(w,h,mode,profile)];assert len(q)==96
     order=Counter();frames={p:[]for p in P};sums={p:{f'{phase}_{clock}':[]for phase in ('scene','draw','swap','total')for clock in ('cpu','wall')}for p in P}
     for group in range(8):
      rr=[x for x in q if int(x['group'])==group];assert len(rr)==12
      tag=rr[0]['order'];order[tag]+=1;assert tag in ('AB','BA')and all(x['order']==tag for x in rr)
      assert [x['path']for x in rr]==list([P[0]]*6+[P[1]]*6 if tag=='AB'else[P[1]]*6+[P[0]]*6)
      by={p:[x for x in rr if x['path']==p]for p in P}
      for p,v in by.items():
       assert [int(x['frame'])for x in v]==list(range(6))
       frames[p].extend(v)
       for k in sums[p]:sums[p][k].append(sum(int(x[k+'_ns'])for x in v))
       for x in v:
        i=int(x['frame']);key=(w,h,mode,profile,group,i);value=tuple(x[k]for k in work_fields);assert stable.setdefault(key,value)==value
        assert all(re.fullmatch(r'[0-9a-f]{16}',x[k])for k in ('pose_digest','ray_digest','pixel_digest'))
        assert g_pixels.setdefault((w,h,mode,profile,group),x['pixel_digest'])==x['pixel_digest']
        assert int(x['actual_mode'])==int(mode=='float_cache')
        assert int(x['attachment_bytes'])==w*h*16 and int(x['color_bytes'])==w*h*8
        assert int(x['owner_payload_bytes'])==18*8192 and int(x['sections'])==18
        assert all(int(x[k])==(0 if p=='direct' else 96)for k in ('map_inline_bytes','session_extra_bytes','service_extra_bytes'))
        m=tuple(int(x[k])for k in ('renderer_cpu_named','renderer_gpu_live','owner_payload_bytes','owner_metadata_bytes','attachment_bytes'))
        assert mem.setdefault((w,h,mode),m)==m
        if mode=='float_cache':assert int(x['cache_hits'])==18 and int(x['rebuilds'])==int(x['upload_bytes'])==0
        else:assert int(x['cache_hits'])==0 and int(x['rebuilds'])==18 and int(x['upload_bytes'])>0
        sc,lc,jc,rays,hits=[int(x[k])for k in ('steps','looks','jumps','rays','hits')]
        if profile=='static':assert sc==lc==jc==rays==hits==0
        else:
         assert sc+jc==1 and lc==int(profile=='mixed') and rays==2 and 0<=hits<=2
        counts[p].update(frames=1,swaps=1,steps=sc,looks=lc,jumps=jc,rays=rays,hits=hits,sections=int(x['sections']),draws=int(x['draws']),cache_hits=int(x['cache_hits']),rebuilds=int(x['rebuilds']),upload=int(x['upload_bytes']))
        for clock in ('cpu','wall'):
         times=[int(x[f'{phase}_{clock}_ns'])for phase in ('scene','draw','swap')];assert all(t>0 for t in times) and int(x[f'total_{clock}_ns'])>=sum(times)
      for p in P:assert len(by[p])==6
      assert [x['sequence']for x in by[P[0]]]==[x['sequence']for x in by[P[1]]]
     assert order=={'AB':4,'BA':4}
     key=f'cpu{cpu}/{w}x{h}/{mode}/{profile}';r=out['cases'][key]={}
     r['paired']={k:paired(sums['ring'][k],sums['direct'][k])for k in sums['ring']}
     r['frame_tails']={p:{clock:tails([int(x[f'total_{clock}_ns'])for x in frames[p]])for clock in ('cpu','wall')}for p in P}
     r['same_work']={'per_arm_frames':48,'per_arm_actual_swaps':48,'owner_payload_bytes':mem[w,h,mode][2],'owner_metadata_bytes':mem[w,h,mode][3],'renderer_cpu_named':mem[w,h,mode][0],'renderer_gpu_live':mem[w,h,mode][1],'attachment_bytes':mem[w,h,mode][4],'map_inline_service_extra_bytes':96}
 assert counts['direct']==counts['ring'] and counts['ring']['frames']==1152
 out['counts']={p:dict(counts[p])for p in P}
 alloc=rows('alloc.csv');assert len(alloc)==12;seen={}
 for x in alloc:
  assert (x['width'],x['height'])==('160','120')and x['mode']in MODES and x['profile']in PROFILES and x['path']in P
  key=(x['mode'],x['profile']);p=x['path'];assert (key,p)not in seen
  value=tuple(x[k]for k in('frames','allocs','reallocs','frees','new_requested','realloc_requested','freed','net_requested_delta','peak_requested_delta','digest','renderer_cpu_named','renderer_gpu_live','owner_payload_bytes','owner_metadata_bytes','attachment_bytes'))
  if (key,P[0])in seen:assert seen[key,P[0]]==value
  seen[key,p]=value
  assert int(x['frames'])==6 and all(int(x[k])==0 for k in('allocs','reallocs','frees','new_requested','realloc_requested','freed','net_requested_delta','peak_requested_delta'))
  assert int(x['map_inline'])==int(x['service_extra'])==(0 if p=='direct' else 96)
  assert tuple(int(x[k])for k in('renderer_cpu_named','renderer_gpu_live','owner_payload_bytes','owner_metadata_bytes','attachment_bytes'))==mem[(160,120,x['mode'])]
 for mode in MODES:
  for profile in PROFILES:assert seen[((mode,profile),'direct')]==seen[((mode,profile),'ring')]
 out['allocation']={'actual_warm_records':12,'frames_per_record':6,'all_Rust_heap_alloc_realloc_free_requested_deltas_zero':True,'inline_map_service_extra_bytes':96,'driver_heap_not_measured':True}
 (R/'summary.json').write_text(json.dumps(out,indent=2)+'\n')
 print('PASS 2304 timed actual frames/192 AB paired groups/192 phase CPU/wall stats,96 per-frame tail sets,12 exact zero-Rust-allocation rows')
 print(out['counts'])
 for k,v in out['cases'].items():
  print(k,'scene',v['paired']['scene_cpu']['paired_median_change_pct'],'draw',v['paired']['draw_cpu']['paired_median_change_pct'],'swap',v['paired']['swap_cpu']['paired_median_change_pct'],'total',v['paired']['total_cpu']['paired_median_change_pct'],v['paired']['total_wall']['paired_median_change_pct'],'wall_p95_p99_ms',[round(v['frame_tails'][p]['wall'][f]/1e6,4)for p in P for f in ('p95_nearest_rank_ns','p99_nearest_rank_ns')])
if __name__=='__main__':main()
