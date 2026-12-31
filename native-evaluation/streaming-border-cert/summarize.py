#!/usr/bin/env python3
"""Median paired deltas; all empirical pairs retained."""
import csv,statistics as s,sys
from collections import defaultdict
print("file,case,pairs,A_median_us,B_median_us,paired_cpu_pct,paired_wall_pct,cpu_wins,worst_cpu_pct,a_rebuild,b_rebuild,a_upload,b_upload,checked_borders,captured_borders,a_metadata,b_metadata")
for p in sys.argv[1:]:
    g=defaultdict(list)
    for r in csv.DictReader(open(p)):g[r["case"]].append(r)
    for case,rs in g.items():
        assert len(rs)==12 and all(r["order"]==("AB" if i%2==0 else "BA") for i,r in enumerate(rs))
        for r in rs:
            assert int(r["a_rebuild"])==int(r["b_rebuild"])+int(r["refresh"])
            assert int(r["a_hits"])+int(r["refresh"])==int(r["b_hits"])
            assert r["a_draws"]==r["b_draws"] and r["a_gpu"]==r["b_gpu"]
            assert int(r["a_upload_bytes"])>=int(r["b_upload_bytes"])
            assert int(r["b_metadata"])-int(r["a_metadata"])==25*256
        a=[int(r["a_cpu_ns"])/int(r["frames"])/1000 for r in rs]
        b=[int(r["b_cpu_ns"])/int(r["frames"])/1000 for r in rs]
        cpu=[100*(y/x-1)for x,y in zip(a,b)]
        wall=[100*(int(r["b_wall_ns"])/int(r["a_wall_ns"])-1)for r in rs]
        r=rs[0]
        print(f"{p},{case},{len(rs)},{s.median(a):.3f},{s.median(b):.3f},{s.median(cpu):.3f},{s.median(wall):.3f},{sum(v<0 for v in cpu)},{max(cpu):.3f},{r['a_rebuild']},{r['b_rebuild']},{r['a_upload_bytes']},{r['b_upload_bytes']},{r['checked_borders']},{r['captured_borders']},{r['a_metadata']},{r['b_metadata']}")
