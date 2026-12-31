#!/usr/bin/env python3
"""Validate exact four arm work and low budget accounting, then paired summaries."""
import csv,sys,collections,statistics
from pathlib import Path
root=Path(sys.argv[1] if len(sys.argv)>1 else Path(__file__).with_name('results'))
print('cpu,case,comparison,metric,pairs,median_ref_ms_per_frame,median_candidate_ms_per_frame,median_paired_pct,wins,range_low_pct,range_high_pct')
names=['packed-diag','immediate','second-sight','full-cache'];orders={'ABDC','BCAD','CDBA','DACB'}
for cpu in (6,7):
 rows=list(csv.DictReader((root/f'host-cpu{cpu}.csv').open()));groups=collections.defaultdict(list)
 for r in rows:groups[r['case'],int(r['group'])].append(r)
 cases=collections.defaultdict(list)
 for (case,g),rr in groups.items():
  assert len(rr)==4 and {r['arm'] for r in rr}==set(names);rs=sorted(rr,key=lambda r:names.index(r['arm']));a,b,c,d=rs
  for k in ('radius','height','order','frames','sections','known','deferred','unsupported','draws'):assert len({r[k] for r in rs})==1
  n=(2*int(a['radius'])+1)**2*int(a['height']);assert int(a['sections'])==n*int(a['frames']);e=min(n,64)
  assert int(a['upload_bytes'])==int(a['known'])*24 and int(a['hits'])==0 and int(a['rebuilds'])==int(a['sections']) and int(a['admitted'])==0 and int(a['streamed'])==int(a['sections'])
  for j,r in enumerate(rs):
   v={k:int(x) for k,x in r.items() if k not in ('case','order','arm')}
   assert v['rebuilds']+v['hits']==v['sections'] and v['admitted']+v['streamed']==v['rebuilds']
   assert v['admitted_bytes']+v['stream_bytes']==v['upload_bytes']<=int(a['upload_bytes'])
   assert v['stream_uploads']<=v['streamed'] and v['uploads']<=v['rebuilds'] and v['uploads']>=v['stream_uploads'] and v['eligible']<=v['rebuilds']
   assert v['total_live']==v['resident_live']+v['stream_live'] and v['peak_total']>=v['total_live'] and v['peak_resident']>=v['resident_live'] and v['peak_stream']>=v['stream_live']
   assert v['uniform_source']==576 and v['cache_vbos']<=v['cache_entries']
   if j==0:assert v['resident_live']==v['peak_resident']==v['cache_metadata']==v['probation_backing']==0
   elif j in (1,2):
    assert v['peak_resident']<=1048576 and v['peak_stream']<=1179648 and v['peak_total']<=2228224
    assert v['cache_entries']<=e and v['cache_metadata']==e*456 and v['probation_backing']==(e*848 if j==2 else 0) and v['probation_records']<=(e if j==2 else 0)
    assert v['object_and_staging']==840 and v['scratch']==589824 and v['cpu_named']==v['scratch']+v['cache_metadata']+v['probation_backing']+v['object_and_staging']
   else:
    assert v['stream_live']==v['peak_stream']==v['streamed']==v['stream_bytes']==v['probation_backing']==0 and v['cache_entries']==n and v['cache_metadata']==n*456
    assert v['object_and_staging']==688 and v['scratch']==589824 and v['cpu_named']==v['scratch']+v['cache_metadata']+v['object_and_staging']
  # Fixed expected work under stable identical shapes, never silent omission.
  if case=='all-cold-max':assert int(c['hits'])==int(c['admitted'])==0 and int(c['streamed'])==392 and int(b['admitted'])==64
  if case=='cold-ramp-max':assert int(b['hits'])==128 and int(c['hits'])==64
  if case in ('warm-max','warm-empty'):assert int(b['hits'])==int(c['hits'])==192 and int(d['hits'])==1176
  if case=='seam-edit':assert int(b['hits'])==int(c['hits'])==int(d['hits'])==80 and int(c['admitted'])==0 and int(c['streamed'])==28
  if case=='rapid-shift':assert int(b['hits'])==int(c['hits'])==int(d['hits'])==0 and int(c['admitted'])==0 and int(c['streamed'])==225
  if case=='horizontal-shift':assert int(b['hits'])==int(d['hits'])==36 and int(c['hits'])==18
  if case=='warm-checker':assert int(b['hits'])==int(c['hits'])==6 and int(d['hits'])==98
  cases[case].append((g,rs))
 assert set(cases)=={'all-cold-max','cold-ramp-max','warm-max','move-vertical','seam-edit','rapid-shift','horizontal-shift','warm-checker','warm-empty'}
 for case,quad in cases.items():
  quad.sort();assert len(quad)==4 and {v[1][0]['order'] for v in quad}==orders and [v[0] for v in quad]==list(range(4))
  for i,j,label in [(0,1,'B/A'),(0,2,'C/A'),(1,2,'C/B'),(0,3,'D/A'),(3,2,'C/D')]:
   for k in ('cpu_ns','wall_ns'):
    a=[int(row[i][k])/int(row[i]['frames']) for _,row in quad];b=[int(row[j][k])/int(row[j]['frames']) for _,row in quad];pct=[(y/x-1)*100 for x,y in zip(a,b)]
    print(','.join(map(str,[cpu,case,label,k,len(pct),round(statistics.median(a)/1e6,6),round(statistics.median(b)/1e6,6),round(statistics.median(pct),4),sum(x<0 for x in pct),round(min(pct),4),round(max(pct),4)])))
