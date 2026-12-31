#!/usr/bin/env python3
"""Summarize matched A/B/C triplets. Refuse incomplete, unbalanced or mixed fixtures."""
import csv
import collections
import itertools
import statistics
import sys
from pathlib import Path

groups = collections.defaultdict(list)
for row in csv.DictReader(Path(sys.argv[1]).open()):
    groups[row["case"]].append(row)
assert len(groups) == 7, "missing cases"
print("case,queries_per_arm_batch,rounds,a_ns_per_query,b_ns_per_query,c_ns_per_query,b_vs_a_paired_pct,c_vs_a_paired_pct,c_vs_b_paired_pct,b_a_wins,c_a_wins,c_b_wins,mean_callbacks_per_query")
for case, rows in groups.items():
    trips=len(rows)
    assert trips > 0 and trips % 6 == 0
    assert collections.Counter(r["order"] for r in rows) == dict.fromkeys(map("".join,itertools.permutations("ABC")), trips//6)
    assert sorted(int(r["round"]) for r in rows) == list(range(trips))
    for key in ("queries","trace_checksum","callbacks_per_cycle","fixture_checksum"):
        assert len({r[key] for r in rows})==1
    n=int(rows[0]["queries"])
    a,b,c = [[int(r[k+"_thread_ns"]) / n for r in rows] for k in "abc"]
    median=statistics.median
    ratio=lambda x,y:100*median([u/v-1 for u,v in zip(x,y)])
    wins=lambda x,y:sum(u<v for u,v in zip(x,y))
    print(f"{case},{n},{trips},{median(a):.4f},{median(b):.4f},{median(c):.4f},{ratio(b,a):.3f},{ratio(c,a):.3f},{ratio(c,b):.3f},{wins(b,a)},{wins(c,a)},{wins(c,b)},{int(rows[0]['callbacks_per_cycle'])/2000:.4f}")
