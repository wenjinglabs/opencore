#!/usr/bin/env python3
"""All complete paired samples, CPU and wall separately."""
import csv,statistics as s,sys
from collections import defaultdict
print("file,case,comparison,pairs,A_median_us,B_median_us,paired_cpu_pct,paired_wall_pct,cpu_wins,worst_cpu_pct")
for p in sys.argv[1:]:
    g=defaultdict(list)
    for r in csv.DictReader(open(p)):g[(r["case"],r["comparison"])].append(r)
    for (case,cmp),rs in g.items():
        assert len(rs)==18 and all(r["order"]==("AB" if i%2==0 else "BA") for i,r in enumerate(rs))
        a=[int(r["a_cpu_ns"])/int(r["sections"])/1000 for r in rs]
        b=[int(r["b_cpu_ns"])/int(r["sections"])/1000 for r in rs]
        cpu=[100*(y/x-1) for x,y in zip(a,b)]
        wall=[100*(int(r["b_wall_ns"])/int(r["a_wall_ns"])-1) for r in rs]
        print(f"{p},{case},{cmp},{len(rs)},{s.median(a):.3f},{s.median(b):.3f},{s.median(cpu):.3f},{s.median(wall):.3f},{sum(v<0 for v in cpu)},{max(cpu):.3f}")
