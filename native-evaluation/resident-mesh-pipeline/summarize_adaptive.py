#!/usr/bin/env python3
"""Summarize balanced matched host runs; no individual device reports."""
import csv, json, math, statistics
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent
PATHS = ("direct", "legacy_unlimited", "eager_lru", "two_touch_lru")
TIMING = ("thread_cpu_ns", "wall_ns", "cycle_cpu_p95_ns", "cycle_wall_p95_ns")
MATCH = ("requests", "loads", "quads", "deferred", "read_digest", "final_digest", "verified_full_trace_digest", "owner_bytes")
COUNTS = ("hits", "misses", "builds", "admissions", "evictions", "invalidated", "first_touch", "budget_bypass",
          "cached_sections", "cache_bytes", "peak_cache_bytes", "scratch_bytes")
def rank(xs, q):
    return sorted(xs)[math.ceil(len(xs)*q)-1]
def med(xs):
    return statistics.median(xs)
def cmp(candidate, baseline):
    out = {}
    for m in TIMING:
        ratios = [(int(b[m])/int(a[m])-1)*100 for a,b in zip(baseline,candidate)]
        out[m] = {"paired_median_delta_percent":round(med(ratios),3),
                  "paired_p95_nearest_rank_delta_percent":round(rank(ratios,.95),3),
                  "wins":sum(v<0 for v in ratios), "pairs":len(ratios)}
    return out
def median_counts(rows):
    return {m:med([int(a[m]) for a in rows]) for m in COUNTS}

def main():
    rows = list(csv.DictReader((ROOT/"adaptive-results/host-paired.csv").open()))
    groups = defaultdict(dict)
    for r in rows:
        key = (r["case"],int(r["cap_bytes"]),int(r["group"]))
        assert r["path"] in PATHS and r["path"] not in groups[key]
        groups[key][r["path"]] = r
    cases = defaultdict(list)
    for (case, cap, group), g in sorted(groups.items()):
        assert set(g)==set(PATHS)
        assert len({tuple(r[m] for m in MATCH) for r in g.values()})==1
        assert len({r["order"] for r in g.values()})==1
        assert all(int(g[p]["cache_bytes"])<=cap and int(g[p]["peak_cache_bytes"])<=cap for p in PATHS[2:])
        cases[case,cap].append(g)
    result=[]
    for (case,cap), gs in cases.items():
        assert len(gs)==12
        for i in range(4):
            c=chr(65+i)
            positions=[g["direct"]["order"].index(c) for g in gs]
            assert [positions.count(j) for j in range(4)]==[3,3,3,3]
        by={p:[g[p] for g in gs] for p in PATHS}
        assert len({tuple(r[m] for m in MATCH) for g in gs for r in g.values()})==1
        counts={p:median_counts(by[p]) for p in PATHS}
        # Old direct path has no internal counters; measured request counts
        # are exact, but do not treat its counter zero as zero rebuilds.
        counts["direct"].update(hits=None,misses=None,builds=None,admissions=None,evictions=None,
                                invalidated=None,first_touch=None,budget_bypass=None)
        result.append({"case":case,"cap_bytes":cap,"groups":len(gs),
            "matched":{m:gs[0]["direct"][m] if "digest" in m else int(gs[0]["direct"][m]) for m in MATCH},
            "median_timing_ns":{p:{m:med([int(r[m]) for r in by[p]]) for m in TIMING} for p in PATHS},
            "median_counters_and_bytes":counts,
            "two_touch_vs_direct":cmp(by["two_touch_lru"],by["direct"]),
            "eager_vs_direct":cmp(by["eager_lru"],by["direct"]),
            "two_touch_vs_equal_budget_eager":cmp(by["two_touch_lru"],by["eager_lru"]),
            "two_touch_vs_unlimited":cmp(by["two_touch_lru"],by["legacy_unlimited"])})
    assert len(result)==18 and len(rows)==864
    (ROOT/"adaptive-results/summary.json").write_text(json.dumps({
        "schema_version":1,"scope":"host_synthetic_resident_mesh_requests_no_gpu_no_disk",
        "timing":"thread CPU and wall; per-cycle nearest rank p95; paired delta medians and nearest rank p95 of 12 (max)",
        "memory":"logical retained slots plus derived entry+quad boxes, separate fixed scratch, excludes owner/RSS/allocator overhead",
        "rows":len(rows),"cases":result},indent=2)+"\n")
if __name__=="__main__": main()
