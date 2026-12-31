#!/usr/bin/env python3
import csv,sys,math
from collections import defaultdict
from statistics import median
g=defaultdict(list)
for r in csv.DictReader(open(sys.argv[1] if len(sys.argv)>1 else "host.csv")):g[r["case"]].append(r)
print("case scan_ms index_ms paired_B/A% wins/18 p95_B/A% result output consumed")
for case,rs in g.items():
    a=[int(r["a_scan_cpu_ns"]) for r in rs];b=[int(r["b_index_cpu_ns"]) for r in rs]
    p95=lambda v:sorted(v)[math.ceil(.95*len(v))-1];r=rs[0]
    print(case,f"{median(a)/1e6:.4f}",f"{median(b)/1e6:.4f}",
          f"{median(100*(v/u-1) for u,v in zip(a,b)):+.1f}",sum(v<u for u,v in zip(a,b)),
          f"{100*(p95(b)/p95(a)-1):+.1f}",r["result"],r["output_count"],r["consumed"])
