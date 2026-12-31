#!/usr/bin/env python3
import csv,sys,math
from collections import defaultdict
from statistics import median
g=defaultdict(list)
for r in csv.DictReader(open(sys.argv[1] if len(sys.argv)>1 else "host.csv")):
    g[r["case"]].append(r)
print("case samples ops/sample median_batch_ms median_us/op p95_batch_avg_us/op packages states items recipes")
for case,rs in g.items():
    v=[int(r["cpu_ns"]) for r in rs];row=rs[0];ops=int(row["operations"])
    p95=sorted(v)[math.ceil(.95*len(v))-1]
    print(case,len(rs),ops,f"{median(v)/1e6:.4f}",f"{median(v)/ops/1000:.4f}",f"{p95/ops/1000:.4f}",
          *[row[k] for k in ["packages","states","items","recipes"]])
