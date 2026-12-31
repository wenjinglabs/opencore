#!/usr/bin/env python3
"""Retain all paired samples and transparent full-signature comparison counts."""
import csv,statistics as s,sys
from collections import defaultdict
print("file,case,radius,pairs,A_median_us,B_median_us,paired_cpu_pct,paired_wall_pct,cpu_wins,worst_cpu_pct")
for p in sys.argv[1:]:
    g=defaultdict(list)
    for r in csv.DictReader(open(p)):g[(r.get("case",r.get("entries")),r["radius"])].append(r)
    for (case,radius),rs in g.items():
        render="frames" in rs[0]
        assert len(rs)==(12 if render else 18) and all(r["order"]==("AB" if i%2==0 else "BA") for i,r in enumerate(rs))
        for r in rs:
            if render:assert all(r["a_"+k]==r["b_"+k] for k in ["rebuild","upload","draws","hits","cpu_mesh","gpu","meta"])
            else:
                area=(2*int(radius)+1)**2
                n=int(case);assert int(r["a_signature_compares"])==int(r["sweeps"])*(n*(n+1)//2+(area-n)*n)
                assert int(r["b_signature_compares"])==int(r["sweeps"])*n
            assert int(r["index_bytes"])==96
        den="frames" if render else "sweeps"
        a=[int(r["a_cpu_ns"])/int(r[den])/1000 for r in rs]
        b=[int(r["b_cpu_ns"])/int(r[den])/1000 for r in rs]
        cpu=[100*(y/x-1)for x,y in zip(a,b)]
        wall=[100*(int(r["b_wall_ns"])/int(r["a_wall_ns"])-1)for r in rs]
        print(f"{p},{case},{radius},{len(rs)},{s.median(a):.3f},{s.median(b):.3f},{s.median(cpu):.3f},{s.median(wall):.3f},{sum(v<0 for v in cpu)},{max(cpu):.3f}")
