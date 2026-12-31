#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
import csv,collections,statistics,math,sys
for fn in sys.argv[1:]:
    print(fn);groups=collections.defaultdict(list)
    for r in csv.DictReader(open(fn)):groups[r["case"],r.get("candidate","cache")].append(r)
    for (case,k),rows in groups.items():
        a=[int(x.get("base_cpu_ns",x.get("direct_cpu_ns"))) for x in rows]
        b=[int(x.get("new_cpu_ns",x.get("cache_cpu_ns"))) for x in rows]
        n=int(rows[0].get("steps",rows[0].get("ops")))
        p95=lambda x:sorted(x)[math.ceil(.95*len(x))-1]
        print(f"{case:12} {k:8} {statistics.median(a)/n/1000:.3f}->{statistics.median(b)/n/1000:.3f} us/op "
              f"paired {statistics.median([(v/u-1)*100 for u,v in zip(a,b)]):+.1f}% "
              f"wins {sum(v<u for u,v in zip(a,b))}/{len(a)} batchP95 {(p95(b)/p95(a)-1)*100:+.1f}%")
