#!/usr/bin/env python3
"""All paired comparisons within balanced actual three-arm triplets."""
import csv,statistics as s,sys
from collections import defaultdict,Counter
print("file,case,triplets,comparison,A_median_us,B_median_us,paired_cpu_pct,paired_wall_pct,cpu_wins,worst_cpu_pct")
for p in sys.argv[1:]:
    groups=defaultdict(dict)
    for r in csv.DictReader(open(p)):
        groups[(r.get("case",r.get("radius")),int(r["triplet"]))][r["arm"]]=r
    cases=defaultdict(list)
    for (case,i),r in groups.items():
        assert len(r)==3 and len({v["order"] for v in r.values()})==1
        assert len({v["digest"] for v in r.values()})==1
        if "frames" in r["base"]:
            b,c=r["cert"],r["split"]
            for k in ["rebuild","refresh","checked","captured","uploads","draws","hits","cpu_mesh","gpu","meta"]:assert b[k]==c[k]
            assert c["draws"]==r["base"]["draws"]
            assert int(c["hot"])==int(r["base"]["meta"])
            assert int(c["hot"])+int(c["cold"])==int(c["meta"])
            assert int(c["cold"])==(512 if case.startswith("low") else 6400)
        cases[case].append(r)
    for case,rs in cases.items():
        assert len(rs)==12
        assert Counter(r["base"]["order"] for r in rs)=={"ABC":2,"CBA":2,"BAC":2,"CAB":2,"ACB":2,"BCA":2}
        den="frames" if "frames" in rs[0]["base"] else "sweeps"
        for x,y in [("base","cert"),("base","split"),("cert","split")]:
            a=[int(r[x]["cpu_ns"])/int(r[x][den])/1000 for r in rs]
            b=[int(r[y]["cpu_ns"])/int(r[y][den])/1000 for r in rs]
            cpu=[100*(v/u-1)for u,v in zip(a,b)]
            wall=[100*(int(r[y]["wall_ns"])/int(r[x]["wall_ns"])-1)for r in rs]
            print(f"{p},{case},{len(rs)},{y}_vs_{x},{s.median(a):.3f},{s.median(b):.3f},{s.median(cpu):.3f},{s.median(wall):.3f},{sum(v<0 for v in cpu)},{max(cpu):.3f}")
