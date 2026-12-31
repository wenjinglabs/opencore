#!/usr/bin/env python3
import csv,sys,math
from collections import defaultdict
from statistics import median
g=defaultdict(list)
for r in csv.DictReader(open(sys.argv[1] if len(sys.argv)>1 else 'host.csv')):g[r['case']].append(r)
print("case distinct A_ms B_ms paired_B/A% wins/18 p95_B/A% A_bytes B_bytes coexist_payload")
for case,rs in g.items():
    a,b=([int(r[x+'_cpu_ns']) for r in rs] for x in 'ab')
    p95=lambda v:sorted(v)[math.ceil(.95*len(v))-1];r=rs[0]
    print(case,r['distinct'],f'{median(a)/1e6:.4f}',f'{median(b)/1e6:.4f}',
          f'{median(100*(v/u-1) for u,v in zip(a,b)):+.1f}',sum(v<u for u,v in zip(a,b)),
          f'{100*(p95(b)/p95(a)-1):+.1f}',r['a_direct_bytes'],r['b_local_bytes'],r['coexisting_payload_bound'])
