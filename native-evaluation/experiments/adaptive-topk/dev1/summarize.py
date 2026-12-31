"""Summarize rotated A/B/C thread CPU samples, without fitting to their noise."""
import csv, json, sys
from collections import defaultdict
from statistics import median
cases=defaultdict(list)
with open(sys.argv[1]) as f:
    for v in csv.DictReader(f):
        cases[v['case']].append(v)
out={}
for name,rs in cases.items():
    vals={s:[int(r[s+'_ns']) for r in rs] for s in 'abc'}
    out[name]={
        "n_groups":len(rs),
        "median_ns":[median(vals[s]) for s in 'abc'],
        "c_vs_a_paired_pct":round(100*median(c/a-1 for c,a in zip(vals['c'],vals['a'])),2),
        "c_vs_b_paired_pct":round(100*median(c/b-1 for c,b in zip(vals['c'],vals['b'])),2),
        "c_faster_than_a":sum(c<a for c,a in zip(vals['c'],vals['a'])),
        "c_faster_than_b":sum(c<b for c,b in zip(vals['c'],vals['b'])),
        "scratch_capacity_bytes":[int(rs[0][s+'_scratch_bytes']) for s in 'abc'],
    }
print(json.dumps(out,indent=2))
