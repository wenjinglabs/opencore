#!/usr/bin/env python3
"""Validate exact draw-only work/memory parity; recompute paired medians."""
import csv,sys,collections,statistics
from pathlib import Path
root=Path(sys.argv[1] if len(sys.argv)>1 else Path(__file__).with_name('results'))
print('cpu,case,comparison,metric,pairs,median_a_ms_per_frame,median_b_ms_per_frame,median_paired_pct,wins,range_low_pct,range_high_pct,baseline_draws,omitted_draws,omitted_vertices,culled_boxes,upload_bytes')
names=['float-diag','float-diag-cull','packed-cache','packed-cache-cull'];orders={'ABDC','BCAD','CDBA','DACB'}
for cpu in (6,7):
 rows=list(csv.DictReader((root/f'host-cpu{cpu}.csv').open()));groups=collections.defaultdict(list)
 for r in rows:groups[r['case'],int(r['group'])].append(r)
 cases=collections.defaultdict(list)
 for (case,g),rr in groups.items():
  assert len(rr)==4 and {r['arm'] for r in rr}==set(names);rs=sorted(rr,key=lambda r:names.index(r['arm']));a,b,c,d=rs
  for k in ('radius','height','order','frames','sections','known','deferred','unsupported'):assert len({r[k] for r in rs})==1
  n=(2*int(a['radius'])+1)**2*int(a['height']);assert int(a['sections'])==n*int(a['frames'])
  for k in ('skipped_draws','skipped_vertices','culled_boxes','left','right','bottom','top','far','frustum_table'):assert b[k]==d[k] and int(a[k])==int(c[k])==0
  assert int(b['frustum_table'])==320;assert int(b['culled_boxes'])==sum(int(b[k]) for k in ('left','right','bottom','top','far'))<=int(b['sections'])
  assert int(b['skipped_draws'])<=int(b['culled_boxes']);assert int(b['skipped_vertices'])%6==0 and int(b['skipped_vertices'])<=int(b['known'])*6
  assert int(a['draws'])==int(c['draws'])==int(b['draws'])+int(b['skipped_draws'])==int(d['draws'])+int(d['skipped_draws'])
  for x,y in ((a,b),(c,d)):
   for k in ('upload_bytes','hits','rebuilds','uploads','evictions','scratch','metadata','cpu_named','logical_gpu','gpu_peak_cache'):assert x[k]==y[k]
  assert int(a['upload_bytes'])==int(a['known'])*6*24 and int(a['uploads'])==int(a['draws']) and int(a['rebuilds'])==int(a['sections']) and int(a['hits'])==0
  assert int(c['hits'])+int(c['rebuilds'])==int(c['sections']) and int(c['uploads'])<=int(c['rebuilds'])
  assert int(c['metadata'])==n*456 and int(c['scratch'])==589824 and int(c['cpu_named'])==589824+n*456+688
  if case=='empty-max':assert int(a['draws'])==int(b['skipped_draws'])==0 and int(b['culled_boxes'])>0
  if case in ('warm-max','rotate-max','edge-max','checker','empty-max'):assert int(c['hits'])==int(c['sections']) and int(c['upload_bytes'])==int(c['rebuilds'])==0
  cases[case].append((g,rs))
 assert set(cases)=={'cold-max','warm-max','rotate-max','edge-max','shift','checker','empty-max'}
 for case,quad in cases.items():
  quad.sort();assert len(quad)==4 and {v[1][0]['order'] for v in quad}==orders and [v[0] for v in quad]==list(range(4))
  for i,j,label in [(0,1,'B/A'),(2,3,'D/C')]:
   for k in ('cpu_ns','wall_ns'):
    a=[int(row[i][k])/int(row[i]['frames']) for _,row in quad];b=[int(row[j][k])/int(row[j]['frames']) for _,row in quad];pct=[(y/x-1)*100 for x,y in zip(a,b)]
    work=[quad[0][1][idx][k] for idx,k in [(i,'draws'),(j,'skipped_draws'),(j,'skipped_vertices'),(j,'culled_boxes'),(j,'upload_bytes')]]
    for _,row in quad:assert work==[row[idx][k] for idx,k in [(i,'draws'),(j,'skipped_draws'),(j,'skipped_vertices'),(j,'culled_boxes'),(j,'upload_bytes')]]
    print(','.join(map(str,[cpu,case,label,k,len(pct),round(statistics.median(a)/1e6,6),round(statistics.median(b)/1e6,6),round(statistics.median(pct),4),sum(x<0 for x in pct),round(min(pct),4),round(max(pct),4),*work])))
