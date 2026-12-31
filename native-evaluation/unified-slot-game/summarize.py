#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Summarize paired host diagnostics, no individual-frame latency claim."""
import csv, math, statistics, sys, collections
for p in sys.argv[1:]:
    print(p)
    groups=collections.defaultdict(list)
    with open(p) as f:
        for row in csv.DictReader(f):groups[row["case"],row["candidate"]].append(row)
    for (case,candidate), rows in groups.items():
        a=[int(r["base_cpu_ns"]) for r in rows];b=[int(r["candidate_cpu_ns"]) for r in rows]
        p95=lambda x:sorted(x)[math.ceil(.95*len(x))-1]
        delta=statistics.median([(v/u-1)*100 for u,v in zip(a,b)])
        print(f"{case:8} {candidate:14} n={len(a):2}, "
              f"medCPU {statistics.median(a)/1e6:.3f} -> {statistics.median(b)/1e6:.3f} ms, "
              f"paired {delta:+.2f}%, wins {sum(v<u for u,v in zip(a,b))}/{len(a)}, "
              f"batch P95 {(p95(b)/p95(a)-1)*100:+.2f}%")
