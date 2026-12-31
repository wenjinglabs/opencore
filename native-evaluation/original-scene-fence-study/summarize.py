#!/usr/bin/env python3
"""Check exact complete-path paired counts, work/receipt pixels, all phases."""
import csv,json,re,statistics
from collections import Counter
from fractions import Fraction
from pathlib import Path
R=Path(__file__).resolve().parent/'results';P=('sync','fence')
SIZES=((160,120),(512,512));MODES=('diagnostic','float_cache');WORK=(0,65536)
def rows(n):
 with (R/n).open()as f:return list(csv.DictReader(f))
def dec(v):return round(float(v),6)
def stats(a,b):
 assert len(a)==len(b)==8 and all(a)and all(b)
 z=[Fraction(100*(x-y),y)for x,y in zip(a,b)]
 return {'sync_median_ns':dec(statistics.median(b)),'fence_median_ns':dec(statistics.median(a)),'sync_p95_nearest_rank_ns':max(b),'fence_p95_nearest_rank_ns':max(a),'paired_median_change_pct':dec(statistics.median(z)),'paired_max_change_pct':dec(max(z)),'wins':sum(x<y for x,y in zip(a,b)),'ties':sum(x==y for x,y in zip(a,b))}
def med(q,k):return dec(statistics.median(int(x[k])for x in q))
def main():
 out={'complete_path':{},'counts':{},'note':'Both arms actual private complete + unchanged default transfer/swap. CPU/wall full scope includes submit, independent CPU work, bounded waits/sleep, transfer/swap + timing overhead. Submit-complete phase scopes differ (fence may include independent work), not comparable as equal-work speed. P95 nearest rank=max of8 per six-frame sums; no physical screen/device claims.'}
 dig={};work={};total={p:Counter()for p in P}
 for cpu in (5,8):
  raw=rows(f'host{cpu}.csv');assert len(raw)==128
  for w,h in SIZES:
   for mode in MODES:
    for n in WORK:
     rr=[x for x in raw if(int(x['width']),int(x['height']),x['mode'],int(x['work_ops']))==(w,h,mode,n)];assert len(rr)==16
     g={p:[]for p in P};order=Counter()
     for i in range(8):
      q=[x for x in rr if int(x['group'])==i];assert len(q)==2;tag=q[0]['order'];order[tag]+=1;assert tag in ('AB','BA')and all(x['order']==tag for x in q)and [x['path']for x in q]==list(P if tag=='AB'else reversed(P))
      for x in q:
       p=x['path'];g[p].append(x)
       assert int(x['frames'])==int(x['completed'])==int(x['swaps'])==6;assert int(x['attachment_bytes'])==w*h*16
       assert int(x['gate_inline_bytes'])==(0 if p=='sync' else 296)
       d=tuple(x[k]for k in('work_digest','receipt_digest','rgba_d24_digest'));assert all(re.fullmatch(r'[a-f0-9]{16}',v)for v in d);assert dig.setdefault((w,h,mode,n,i),d)==d
       assert work.setdefault((n,i),x['work_digest'])==x['work_digest']
       polls,to,pen=[int(x[k])for k in('polls','timeouts','pending_wall_ns')]
       if p=='sync':assert polls==to==pen==0 and x['submit_complete_wall_ns']==x['submit_wall_ns']
       else:assert polls==to+6 and pen>0 and int(x['submit_complete_wall_ns'])>=int(x['submit_wall_ns'])+int(x['work_wall_ns'])+int(x['wait_wall_ns'])
       for clock in ('cpu','wall'):
        ts=[int(x[f'{k}_{clock}_ns'])for k in('submit','work','wait','transfer')];assert all(t>0 for t in ts)
        assert int(x[f'total_{clock}_ns'])>=sum(ts)
       # Full path includes complete proof before actual final transfer.
       assert int(x['total_wall_ns'])>=int(x['submit_complete_wall_ns'])+int(x['transfer_wall_ns'])
       total[p].update(frames=6,completed=6,swaps=6,polls=polls,timeouts=to)
     assert order=={'AB':4,'BA':4}
     key=f'cpu{cpu}/{w}x{h}/{mode}/work{n}'
     d=out['complete_path'][key]={clock:stats([int(x[f'total_{clock}_ns'])for x in g['fence']],[int(x[f'total_{clock}_ns'])for x in g['sync']])for clock in('cpu','wall')}
     d['phase_medians']={p:{k:med(g[p],k)for k in ('submit_cpu_ns','submit_wall_ns','work_cpu_ns','work_wall_ns','wait_cpu_ns','wait_wall_ns','transfer_cpu_ns','transfer_wall_ns','submit_complete_wall_ns','pending_wall_ns')}for p in P}
     d['same_work']={'pairs':8,'frames_per_arm':48,'attachment_bytes':w*h*16,'fence_gate_inline_bytes':296,'fence_polls':sum(int(x['polls'])for x in g['fence']),'fence_timeouts':sum(int(x['timeouts'])for x in g['fence']),'pulse_work_iterations':n}
 assert total['sync']['frames']==total['fence']['frames']==768
 out['counts']={p:dict(total[p])for p in P}
 (R/'summary.json').write_text(json.dumps(out,indent=2)+'\n')
 print('PASS 256 timed rows/128 balanced pairs/32 full CPU/wall stats, exact 1536 complete frames/swaps, all phase counts and scope')
 print(out['counts'])
 for key,v in out['complete_path'].items():
    print(key,'CPU',v['cpu']['paired_median_change_pct'],v['cpu']['wins'],v['cpu']['paired_max_change_pct'],'wall',v['wall']['paired_median_change_pct'],v['wall']['wins'],v['wall']['paired_max_change_pct'],'ns/frame CPU',v['cpu']['sync_median_ns']/6,v['cpu']['fence_median_ns']/6,'wall',v['wall']['sync_median_ns']/6,v['wall']['fence_median_ns']/6,'timeouts',v['same_work']['fence_timeouts'])
if __name__=='__main__':main()
