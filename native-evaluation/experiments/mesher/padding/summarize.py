#!/usr/bin/env python3
"""Twelve alternating measured AB/BA batches, after two warm batches. Paired median ratios."""
import csv, statistics as s, sys
from collections import defaultdict
rows=defaultdict(list)
with open(sys.argv[1]) as f:
    for r in csv.DictReader(f):
        a,b=[int(r[k])/int(r['section_fills'])/1000 for k in ('a_cpu_ns','b_cpu_ns')]
        rows[(r['family'],r['mask_hex'],r['scene'])].append((a,b))
print('family,mask,scene,n,median_a_us,median_b_us,median_paired_cpu_delta_pct,b_faster')
for (family,mask,name),pairs in rows.items():
    assert len(pairs)==12
    a,b=zip(*pairs)
    print(f'{family},{mask},{name},{len(pairs)},{s.median(a):.3f},{s.median(b):.3f},{100*s.median(y/x-1 for x,y in pairs):+.2f},{sum(y<x for x,y in pairs)}')
