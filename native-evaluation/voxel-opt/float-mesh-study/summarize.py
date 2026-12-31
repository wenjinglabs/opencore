#!/usr/bin/env python3
import csv, json, pathlib, statistics
P=pathlib.Path(__file__).resolve().parent/"results"
out={}
names=["terrain","empty","solid","checker","sparse","dense","terrain-edit","checker-edit"]
for f in sorted(P.glob("production-*.csv")):
    data=list(csv.DictReader(f.open()))
    results={}
    for i,name in enumerate(names):
        rows=[r for r in data if int(r["scene"])==i]
        assert len(rows)==12 and sum(r["order"]=="AB" for r in rows)==6
        def metric(field):
            a=[int(r["a_"+field+"_ns"]) for r in rows]
            b=[int(r["b_"+field+"_ns"]) for r in rows]
            return {"paired_median_change_pct":round(100*statistics.median(x/y-1 for x,y in zip(b,a)),3),
                "wins":sum(x<y for x,y in zip(b,a)),
                "max_sample_change_pct":round(100*(max(b)/max(a)-1),3),
                "median_a_ns":statistics.median(a),"median_b_ns":statistics.median(b)}
        results[name]={"wall":metric("wall"),"thread_cpu":metric("cpu"),
            "reps":int(rows[0]["reps"]),"vertices":int(rows[0]["vertices"]),
            "retained_vertices_capacity_both":int(rows[0]["capacity"])}
    out[f.stem]=results
print(json.dumps(out,indent=2,sort_keys=True))
