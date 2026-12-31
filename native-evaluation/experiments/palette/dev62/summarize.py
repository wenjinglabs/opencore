#!/usr/bin/env python3
"""Summarize paired raw timing log; unit is ns per batch, not per section."""
import collections, csv, statistics, sys
for fn in sys.argv[1:]:
    groups=collections.defaultdict(list)
    with open(fn) as f:
        for row in csv.reader(f):
            if len(row)==5 and row[0]=="time":
                groups[row[1]].append(tuple(map(int,row[3:])))
    print(fn, "pattern,pairs,base_median_us,candidate_median_us,change_of_medians_pct,paired_median_change_pct,candidate_faster_pairs")
    for key,pairs in groups.items():
        a,b=map(statistics.median,zip(*pairs))
        ratios=[y/x for x,y in pairs]
        print(f"{key},{len(pairs)},{a/1e3:.1f},{b/1e3:.1f},{100*(b/a-1):.1f},{100*(statistics.median(ratios)-1):.1f},{sum(v<1 for v in ratios)}")
