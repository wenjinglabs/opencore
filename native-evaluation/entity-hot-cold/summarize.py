#!/usr/bin/env python3
"""Exact paired host study: CPU/wall samples; no physical ARM inference."""
import csv,statistics
from pathlib import Path
root=Path(__file__).resolve().parent/"results"
for file in sorted(root.glob("host*.csv")):
    data=list(csv.DictReader(file.open()))
    groups={}
    for row in data:
        k=tuple(row[x]for x in ("entities","kind","cold_mode","group"))
        assert row["path"] not in groups.setdefault(k,{})
        groups[k][row["path"]]=row
    assert len(data)==288 and len(groups)==96 and all(set(g)=={"0","1","2"}for g in groups.values())
    print(file.name)
    for case in sorted({k[:3]for k in groups}):
        rows=[g for k,g in groups.items()if k[:3]==case]
        assert len(rows)==12
        assert all(len({r["digest"]for r in g.values()})==1 for g in rows)
        for path in ("1","2"):
            for metric in ("cpu_ns","wall_ns"):
                vals=[100*(int(g[path][metric])/int(g["0"][metric])-1)for g in rows]
                print(",".join(case),path,metric,"paired_median_pct",round(statistics.median(vals),3),"worst_pct",round(max(vals),3),"wins",sum(v<0 for v in vals))
