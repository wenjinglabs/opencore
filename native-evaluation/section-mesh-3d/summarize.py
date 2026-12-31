#!/usr/bin/env python3
"""Paired deltas within balanced 3-arm cycles, all exact workload counts."""
import csv,statistics as s,sys
from collections import defaultdict,Counter
print("file,case,triplets,comparison,A_median_us,B_median_us,paired_cpu_pct,paired_wall_pct,cpu_wins,worst_cpu_pct")
for p in sys.argv[1:]:
    g=defaultdict(dict)
    for r in csv.DictReader(open(p)):g[(r["case"],int(r["triplet"]))][r["arm"]]=r
    cases=defaultdict(list)
    for (case,t),rs in g.items():
        assert len(rs)==3 and len({v["order"] for v in rs.values()})==1
        for k in ["sections","vertices_per_pass","scratch_bytes","known","deferred","unsupported"]:assert len({v[k] for v in rs.values()})==1
        assert int(rs["classes"]["extra_class_backing"])==5632
        assert int(rs["scalar"]["extra_class_backing"])==int(rs["indexed"]["extra_class_backing"])==0
        cases[case].append(rs)
    for case,rs in cases.items():
        assert len(rs)==18
        assert Counter(r["scalar"]["order"] for r in rs)=={"ABC":3,"CBA":3,"BAC":3,"CAB":3,"ACB":3,"BCA":3}
        for x,y in [("scalar","indexed"),("scalar","classes"),("indexed","classes")]:
            a=[int(r[x]["cpu_ns"])/int(r[x]["sections"])/1000 for r in rs];b=[int(r[y]["cpu_ns"])/int(r[y]["sections"])/1000 for r in rs]
            cpu=[100*(v/u-1)for u,v in zip(a,b)];wall=[100*(int(r[y]["wall_ns"])/int(r[x]["wall_ns"])-1)for r in rs]
            print(f"{p},{case},{len(rs)},{y}_vs_{x},{s.median(a):.3f},{s.median(b):.3f},{s.median(cpu):.3f},{s.median(wall):.3f},{sum(v<0 for v in cpu)},{max(cpu):.3f}")
