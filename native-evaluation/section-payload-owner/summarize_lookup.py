#!/usr/bin/env python3
"""Validate and summarize paired owner lookup runs; no user/device data."""
import csv, json, math, statistics
from pathlib import Path
from collections import defaultdict
P=Path(__file__).resolve().parent/"lookup-results"
PATHS=("section_view","section_cells","section_cell","global_view","global_block")
SAME=("queries","misses","timed_digest","exact_trace_digest","resident_payload_bytes","owner_metadata_bytes","owner_inline_bytes")
def compare(a,b):
    result={}
    for m in ("thread_cpu_ns","wall_ns"):
        ratios=[(int(y[m])/int(x[m])-1)*100 for x,y in zip(a,b)]
        absolute=[(int(y[m])-int(x[m]))/int(x["queries"]) for x,y in zip(a,b)]
        result[m]={
            "paired_median_delta_percent":round(statistics.median(ratios),4),
            "paired_p95_nearest_rank_delta_percent":round(sorted(ratios)[math.ceil(.95*len(ratios))-1],4),
            "worst_observed_delta_percent":round(max(ratios),4),
            "paired_median_absolute_ns_per_query":round(statistics.median(absolute),4),
            "wins":sum(r<0 for r in ratios),"pairs":len(ratios)}
    return result
def main():
    rows=list(csv.DictReader((P/"host-paired.csv").open()))
    groups=defaultdict(dict)
    for r in rows:
        k=(r["case"],int(r["group"]))
        assert r["path"] not in groups[k] and r["path"] in PATHS
        groups[k][r["path"]]=r
    cases=defaultdict(list)
    for (case,group),g in sorted(groups.items()):
        assert set(g)==set(PATHS)
        assert len({tuple(r[k] for k in SAME) for r in g.values()})==1
        assert len({r["order"] for r in g.values()})==1
        cases[case].append(g)
    result=[]
    for case,gs in sorted(cases.items()):
        assert len(gs)==20
        for p in range(5):
            positions=[g["section_view"]["order"].index(chr(65+p)) for g in gs]
            assert [positions.count(i) for i in range(5)]==[4]*5
        same={tuple(r[k] for k in SAME) for g in gs for r in g.values()}
        assert len(same)==1
        paths={p:[g[p] for g in gs] for p in PATHS}
        first=gs[0]["section_view"]
        result.append({"case":case,"groups":len(gs),
            "matched":{k:first[k] if "digest" in k else int(first[k]) for k in SAME},
            "median_ns_per_query":{p:{m:round(statistics.median(int(r[m])/int(r["queries"]) for r in paths[p]),4) for m in ("thread_cpu_ns","wall_ns")} for p in PATHS},
            "section_cells_vs_stamped_view":compare(paths["section_view"],paths["section_cells"]),
            "section_cell_vs_stamped_view":compare(paths["section_view"],paths["section_cell"]),
            "global_block_vs_stamped_global_view":compare(paths["global_view"],paths["global_block"])})
    assert len(rows)==500 and len(result)==5
    (P/"summary.json").write_text(json.dumps({"schema_version":1,
      "scope":"host original synthetic immutable typed owner single-cell read traces",
      "cases":result,"timing":"paired CPU/wall, p95 nearest rank of 20 run ratios, not frame p95",
      "memory":"identical Owner data layout and logical backing bytes, new read methods allocate nothing",
      "rows":len(rows)},indent=2)+"\n")
if __name__=="__main__":main()
