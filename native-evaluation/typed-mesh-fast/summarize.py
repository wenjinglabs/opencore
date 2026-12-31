#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
import csv, collections, statistics, math, sys
for file in sys.argv[1:]:
    print(file)
    groups=collections.defaultdict(list)
    with open(file) as f:
        for r in csv.DictReader(f):groups[r["case"]].append(r)
    for case, rows in groups.items():
        a=[int(r["base_cpu_ns"]) for r in rows];b=[int(r["fast_cpu_ns"]) for r in rows]
        p95=lambda xs:sorted(xs)[math.ceil(.95*len(xs))-1]
        print(f"{case:12} {statistics.median(a)/1e6:7.3f} -> {statistics.median(b)/1e6:7.3f} ms, "
              f"paired {statistics.median([(v/u-1)*100 for u,v in zip(a,b)]):+6.2f}%, "
              f"wins {sum(v<u for u,v in zip(a,b))}/{len(a)}, "
              f"batch P95 {(p95(b)/p95(a)-1)*100:+6.2f}% "
              f"n={rows[0]['rebuilds']} vertices={rows[0]['vertices']} cap={rows[0]['capacity']}")
