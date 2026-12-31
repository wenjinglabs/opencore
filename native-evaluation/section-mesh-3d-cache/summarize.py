#!/usr/bin/env python3
"""Validate exact four-arm work/capacity and recompute paired completed-frame timings."""
import csv,sys,collections,statistics,itertools
from pathlib import Path
root=Path(sys.argv[1] if len(sys.argv)>1 else Path(__file__).with_name('results'))
print('cpu,case,comparison,metric,pairs,median_a_ms_per_frame,median_b_ms_per_frame,median_paired_pct,wins,range_low_pct,range_high_pct')
names=['float-diag','packed-diag','float-cache','packed-cache']
orders={'ABDC','BCAD','CDBA','DACB'}
for cpu in (6,7):
 rows=list(csv.DictReader((root/f'host-cpu{cpu}.csv').open()));groups=collections.defaultdict(list)
 for r in rows:groups[r['case'],int(r['group'])].append(r)
 cases=collections.defaultdict(list)
 for (case,g),rr in groups.items():
  assert len(rr)==4 and {r['arm'] for r in rr}==set(names);rs=sorted(rr,key=lambda r:names.index(r['arm']))
  a,b,c,d=rs
  for k in ('radius','height','order','frames','sections','known','deferred','unsupported','draws'):
   assert len({v[k] for v in rs})==1
  assert int(a['sections'])==(2*int(a['radius'])+1)**2*int(a['height'])*int(a['frames'])
  for src in (a,b):
   assert int(src['hits'])==0 and int(src['rebuilds'])==int(src['sections']) and int(src['uploads'])==int(src['draws']) and int(src['evictions'])==0
   assert int(src['upload_bytes'])==int(src['known'])*6*(24 if src is a else 4)
  for k in ('hits','rebuilds','uploads','evictions','metadata','object_and_staging','entries','vbos'):assert c[k]==d[k]
  for x,y in ((a,b),(c,d)):
   for k in ('upload_bytes','gpu_live','gpu_peak_old_plus_incoming'):assert int(x[k])==6*int(y[k])
  for q in (c,d):
   assert int(q['hits'])+int(q['rebuilds'])==int(q['sections']) and int(q['uploads'])<=int(q['rebuilds'])
   assert int(q['cpu_named_cache'])==int(q['scratch'])+int(q['metadata'])+int(q['object_and_staging'])
   assert int(q['entries'])==(2*int(q['radius'])+1)**2*int(q['height'])
   assert int(q['metadata'])==456*int(q['entries']) and int(q['object_and_staging'])==688 and int(q['vbos'])<=int(q['entries'])
   assert int(q['scratch'])==147456*(24 if q is c else 4)
   assert int(q['gpu_peak_old_plus_incoming'])>=int(q['gpu_live'])>=0
   assert int(q['gpu_peak_old_plus_incoming'])<=(128*1024*1024 if q is c else (128*1024*1024)//6)
  assert [int(r['uniform_source']) for r in rs]==[0,576,0,576]
  if case.startswith('warm') or case=='move-vertical':assert int(c['hits'])==int(c['sections']) and int(c['rebuilds'])==int(c['upload_bytes'])==0
  if case=='seam-edit':assert int(c['rebuilds'])==28 and int(c['hits'])==80
  if case=='cold-switch-max':assert int(c['hits'])==0 and int(c['rebuilds'])==392
  if case=='rapid-shift':assert int(c['hits'])==0
  if case=='horizontal-shift':assert 0<int(c['hits'])<int(c['sections'])
  cases[case].append((g,rs))
 assert set(cases)=={'cold-switch-max','warm-max','move-vertical','seam-edit','rapid-shift','horizontal-shift','warm-checker','warm-empty'}
 for case,quad in cases.items():
  quad.sort();assert len(quad)==4 and {v[1][0]['order'] for v in quad}==orders and [v[0] for v in quad]==list(range(4))
  for i,j,label in [(0,1,'B/A'),(0,2,'C/A'),(1,3,'D/B'),(2,3,'D/C'),(0,3,'D/A')]:
   for k in ('cpu_ns','wall_ns'):
    a=[int(row[i][k])/int(row[i]['frames']) for _,row in quad];b=[int(row[j][k])/int(row[j]['frames']) for _,row in quad];pct=[(y/x-1)*100 for x,y in zip(a,b)]
    print(','.join(map(str,[cpu,case,label,k,len(pct),round(statistics.median(a)/1e6,6),round(statistics.median(b)/1e6,6),round(statistics.median(pct),4),sum(x<0 for x in pct),round(min(pct),4),round(max(pct),4)])))
