#!/usr/bin/env python3
"""Validate balanced triplets, exact work/payload accounting and paired timings."""
import csv,sys,itertools,statistics,collections
from pathlib import Path
root=Path(sys.argv[1] if len(sys.argv)>1 else Path(__file__).with_name('results'))
print('kind,cpu,case,candidate,metric,pairs,median_a_ms,median_candidate_ms,median_paired_pct,pair_wins,range_low_pct,range_high_pct,scratch_a,scratch_candidate,upload_a,upload_candidate,logical_vbo_a,logical_vbo_candidate,old_plus_incoming_a,old_plus_incoming_candidate')
for kind,cpu in itertools.product(['mesh','gles'],[6,7]):
 rows=list(csv.DictReader((root/f'{kind}-cpu{cpu}.csv').open()));groups=collections.defaultdict(list)
 for r in rows:groups[(r['case'],int(r['triplet']))].append(r)
 sets=collections.defaultdict(list)
 for (case,i),rs in groups.items():
  assert len(rs)==3 and {r['arm'] for r in rs}=={'float','packed','face'}
  for k in ('radius','height','order','repeats','sections','known','deferred','unsupported'):
   assert len({r[k] for r in rs})==1
  a,b,c=sorted(rs,key=lambda r:['float','packed','face'].index(r['arm']))
  assert a['sections']==str((2*int(a['radius'])+1)**2*int(a['height']))
  for r in rs:
   assert all(int(r[k])>=0 for k in ['scratch','known','deferred','unsupported','cpu_ns','wall_ns'])
  assert int(a['scratch'])<=147456*24 and int(b['scratch'])<=147456*4 and int(c['scratch'])<=24576*4
  if kind=='mesh':
   assert a['vertices']==b['vertices']==c['vertices']==str(int(a['known'])*6)
  else:
   assert a['draws']==b['draws']==c['draws']
   assert int(a['upload_bytes'])==int(a['known'])*144
   for k in ('upload_bytes','logical_vbo','old_plus_incoming'):
    assert int(a[k])==int(b[k])*6==int(c[k])*36
   assert [int(r['uniform_source']) for r in (a,b,c)]==[0,576,576]
  sets[case].append((i,a,b,c))
 assert set(sets)=={'empty','sparse','vertical','dense','checker'}
 for case,triplets in sets.items():
  triplets.sort();expected=12 if kind=='mesh' else 6;assert len(triplets)==expected
  assert [v[0] for v in triplets]==list(range(expected));assert collections.Counter(v[1]['order'] for v in triplets)=={''.join(v):expected//6 for v in itertools.permutations('ABC')}
  for j,name in [(2,'packed'),(3,'face')]:
   for metric in ('cpu_ns','wall_ns'):
    pa=[int(v[1][metric])/int(v[1]['repeats']) for v in triplets];pb=[int(v[j][metric])/int(v[j]['repeats']) for v in triplets];pct=[100*(b/a-1) for a,b in zip(pa,pb)];first=triplets[0]
    for v in triplets:
     for k in ('scratch','upload_bytes','logical_vbo','old_plus_incoming'):
      if k in v[1]:assert v[1][k]==first[1][k] and v[j][k]==first[j][k]
    mem=[str(first[idx].get(k,'')) for k in ['scratch','upload_bytes','logical_vbo','old_plus_incoming'] for idx in (1,j)]
    print(','.join(map(str,[kind,cpu,case,name,metric,len(pct),round(statistics.median(pa)/1e6,6),round(statistics.median(pb)/1e6,6),round(statistics.median(pct),4),sum(x<0 for x in pct),round(min(pct),4),round(max(pct),4),*mem])))
