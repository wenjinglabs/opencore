#!/usr/bin/env python3
import csv, math, sys
from collections import defaultdict
from statistics import median
p=sys.argv[1] if len(sys.argv)>1 else 'host-final.csv'
groups=defaultdict(list)
for r in csv.DictReader(open(p)): groups[r['case']].append(r)
print('case A_ms B_ms C_ms paired_B/A% paired_C/A% winsB winsC p95B/A% p95C/A% B_initial/final/peak_B C_prepare_median_ns')
for case,rr in groups.items():
    a,b,c=([int(r[x+'_cpu_ns']) for r in rr] for x in 'abc')
    p95=lambda v: sorted(v)[math.ceil(.95*len(v))-1]
    d=lambda x: median(100*(v/u-1) for u,v in zip(a,x))
    w=lambda x: sum(v<u for u,v in zip(a,x))
    r=rr[0]
    print(case,*(f'{median(x)/1e6:.4f}' for x in [a,b,c]),
        f'{d(b):+.1f}', f'{d(c):+.1f}', w(b),w(c),
        f'{100*(p95(b)/p95(a)-1):+.1f}',f'{100*(p95(c)/p95(a)-1):+.1f}',
        '/'.join(r['b_'+x] for x in ['initial','final','peak']),
        median(int(r['c_prepare_cpu_ns']) for r in rr))
