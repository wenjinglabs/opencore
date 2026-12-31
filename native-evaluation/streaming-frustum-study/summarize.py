#!/usr/bin/env python3
"""Retain every balanced pair, report median paired CPU/wall deltas."""
import csv,statistics as s,sys
from collections import defaultdict
print("file,case,radius,pairs,A_median_us,B_median_us,paired_cpu_pct,paired_wall_pct,cpu_wins,worst_cpu_pct,base_draws,cull_draws,omitted,upload_bytes")
for p in sys.argv[1:]:
    g=defaultdict(list)
    for r in csv.DictReader(open(p)):g[(r["case"],r["radius"])].append(r)
    for (case,radius),rs in g.items():
        assert len(rs)==12 and all(r["order"]==("AB" if i%2==0 else "BA") for i,r in enumerate(rs))
        for r in rs:
            assert int(r["a_draws"])==int(r["b_draws"])+int(r["culled"])
            assert all(r["a_"+k]==r["b_"+k] for k in ("rebuild","upload_bytes","hits","cpu_mesh","gpu","metadata"))
        a=[int(r["a_cpu_ns"])/int(r["frames"])/1000 for r in rs]
        b=[int(r["b_cpu_ns"])/int(r["frames"])/1000 for r in rs]
        cpu=[100*(y/x-1)for x,y in zip(a,b)]
        wall=[100*(int(r["b_wall_ns"])/int(r["a_wall_ns"])-1)for r in rs]
        r=rs[0]
        print(f"{p},{case},{radius},{len(rs)},{s.median(a):.3f},{s.median(b):.3f},{s.median(cpu):.3f},{s.median(wall):.3f},{sum(v<0 for v in cpu)},{max(cpu):.3f},{r['a_draws']},{r['b_draws']},{r['culled']},{r['a_upload_bytes']}")
