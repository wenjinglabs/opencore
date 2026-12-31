#!/usr/bin/env python3
import csv,statistics
from pathlib import Path
root=Path(__file__).resolve().parent/"results"
for f in sorted(root.glob("*[67].csv")):
    rows=list(csv.DictReader(f.open()));g={}
    for r in rows:
        k=(r["plates"],r["mode"],r["group"]);assert r["path"] not in g.setdefault(k,{})
        g[k][r["path"]]=r
    print(f.name,len(rows))
    for k in sorted({x[:2]for x in g}):
        groups=[v for a,v in g.items()if a[:2]==k];assert len(groups)==12
        paths=sorted(groups[0]);assert all(sorted(d)==paths and len({r["digest"]for r in d.values()})==1 for d in groups)
        for path in paths[1:]:
            for metric in ("cpu_ns","wall_ns"):
                v=[100*(int(d[path][metric])/int(d["0"][metric])-1)for d in groups]
                print(",".join(k),path,metric,"paired_median_pct",round(statistics.median(v),3),"worst_pct",round(max(v),3),"wins",sum(x<0 for x in v))
