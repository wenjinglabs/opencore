#!/usr/bin/env python3
"""Median relative CPU change within each rotated triple, not ratios of medians."""
import csv, statistics as s, sys
from collections import defaultdict
rows=defaultdict(list)
for fname in sys.argv[1:]:
    for r in csv.DictReader(open(fname)):
        ts=[int(r[k])/int(r['section_fills'])/1000 for k in ('a_cpu_ns','b_cpu_ns','c_cpu_ns')]
        rows[(r['family'],r['scene'])].append(ts)
print('family,scene,n,a_us,b_us,c_us,b_a_delta_pct,c_a_delta_pct,c_b_delta_pct,b_a_wins,c_a_wins,c_b_wins')
for (f,scene),rs in rows.items():
    a,b,c=zip(*rs)
    def d(x,y):return 100*s.median(j/i-1 for i,j in zip(x,y))
    def w(x,y):return sum(j<i for i,j in zip(x,y))
    print(f'{f},{scene},{len(rs)},{s.median(a):.3f},{s.median(b):.3f},{s.median(c):.3f},{d(a,b):+.2f},{d(a,c):+.2f},{d(b,c):+.2f},{w(a,b)},{w(a,c)},{w(b,c)}')
