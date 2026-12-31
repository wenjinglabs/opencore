#!/usr/bin/env python3
"""Read exact paired CSV files; deltas are median of paired B/A CPU/wall."""
import csv,statistics as s,sys
from collections import defaultdict
print("file,case,pairs,A_median_us,B_median_us,paired_cpu_pct,paired_wall_pct,cpu_wins,worst_cpu_pct")
for path in sys.argv[1:]:
    groups=defaultdict(list)
    with open(path)as f:
        for r in csv.DictReader(f):groups[r["case"]].append(r)
    for key,rows in groups.items():
        den="builds" if "builds" in rows[0] else "frames"
        assert len(rows)==(18 if den=="builds" else 12)
        assert all(r["order"]==("AB" if i%2==0 else "BA") for i,r in enumerate(rows))
        a=[int(r["a_cpu_ns"])/int(r[den])/1000 for r in rows]
        b=[int(r["b_cpu_ns"])/int(r[den])/1000 for r in rows]
        ratios=[100*(y/x-1) for x,y in zip(a,b)]
        wall=[100*(int(r["b_wall_ns"])/int(r["a_wall_ns"])-1) for r in rows]
        print(f"{path},{key},{len(rows)},{s.median(a):.3f},{s.median(b):.3f},{s.median(ratios):.3f},{s.median(wall):.3f},{sum(x<0 for x in ratios)},{max(ratios):.3f}")
