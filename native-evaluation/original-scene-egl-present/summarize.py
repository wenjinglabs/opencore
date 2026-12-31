#!/usr/bin/env python3
"""Validate actual swap/route sequence and byte accounting; absolute timing."""
import csv,sys,collections,statistics
from pathlib import Path
root=Path(sys.argv[1] if len(sys.argv)>1 else Path(__file__).with_name('results'))
print('cpu,width,height,metric,pairs,repeats,median_swap_only_us,median_validated_color_swap_us,median_paired_extra_us,min_validated_us,max_validated_us,source_attachment_bytes,default_color_logical_bytes,color_copy_read_write_bytes')
for cpu in (6,7):
 rows=list(csv.DictReader((root/f'host-cpu{cpu}.csv').open()));g=collections.defaultdict(list);q=collections.defaultdict(list)
 for r in rows:g[int(r['width']),int(r['height']),int(r['pair'])].append(r)
 for (w,h,i),rs in g.items():
  assert len(rs)==2 and {r['arm'] for r in rs}=={'swap-only','validated-color-swap'};a,b=sorted(rs,key=lambda r:r['arm']=='validated-color-swap')
  assert a['order']==b['order']==('AB' if i%2==0 else 'BA') and a['repeats']==b['repeats']=='32'
  assert int(a['swaps'])==int(b['swaps'])==32 and int(a['validated_copies'])==0 and int(b['validated_copies'])==32
  assert int(a['color_copy_read_write_bytes_per_call'])==0 and int(b['color_copy_read_write_bytes_per_call'])==w*h*8
  for r in rs:assert int(r['source_attachment_bytes'])==w*h*16 and int(r['default_color_logical_bytes'])==w*h*4
  base=1+33*i;assert int(b['route_sequence'])==base+32 and int(a['route_sequence'])==base+(32 if i%2 else 0)
  q[w,h].append((i,a,b))
 assert set(q)=={(160,120),(320,240),(512,512)}
 for (w,h),ps in q.items():
  ps.sort();assert [v[0] for v in ps]==list(range(12))
  for m in ('cpu_ns','wall_ns'):
   a=[int(v[1][m])/32/1000 for v in ps];b=[int(v[2][m])/32/1000 for v in ps];extra=[y-x for x,y in zip(a,b)]
   print(','.join(map(str,[cpu,w,h,m,len(ps),32,round(statistics.median(a),6),round(statistics.median(b),6),round(statistics.median(extra),6),round(min(b),6),round(max(b),6),w*h*16,w*h*4,w*h*8])))
