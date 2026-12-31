#!/usr/bin/env python3
import csv,sys,statistics,collections
from pathlib import Path
root=Path(sys.argv[1] if len(sys.argv)>1 else Path(__file__).with_name('results'))
print('cpu,radius,height,sections,samples,poses,repeats,culled_over_poses,median_cpu_ns_per_frame,median_wall_ns_per_frame')
for cpu in [6,7]:
 groups=collections.defaultdict(list)
 for r in csv.DictReader((root/f'math-cpu{cpu}.csv').open()):groups[(int(r['radius']),int(r['height']),int(r['sections']))].append(r)
 for (rad,h,n),rs in groups.items():
  assert n==(2*rad+1)**2*h and len(rs)==12 and [int(r['sample']) for r in rs]==list(range(12))
  poses=int(rs[0]['poses']);reps=int(rs[0]['repeats']);culled=int(rs[0]['culled_per_sweep']);assert all(int(r['poses'])==poses and int(r['repeats'])==reps and int(r['culled_per_sweep'])==culled for r in rs)
  print(','.join(map(str,[cpu,rad,h,n,len(rs),poses,reps,culled,round(statistics.median(int(r['cpu_ns'])/(poses*reps) for r in rs),4),round(statistics.median(int(r['wall_ns'])/(poses*reps) for r in rs),4)])))
