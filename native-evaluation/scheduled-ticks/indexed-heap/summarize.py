#!/usr/bin/env python3
"""Verify paired exact event evidence and requested-allocator measurements."""
import csv,json,statistics,math
from collections import defaultdict
from pathlib import Path
ROOT=Path(__file__).resolve().parent/"results"
PATHS=("sorted","wheel","indexed")
MATCH=("n","limit","horizon","reps","operations","scheduled","cancel_attempts","pop_attempts","advances","duplicates","emitted","trace_digest","peak_live")
METRICS=("peak_live","peak_overflow","peak_bucket","promotions")
def compare(a,b,m):
    x=[(int(y[m])/int(z[m])-1)*100 for z,y in zip(a,b)]
    return {"paired_median_delta_percent":round(statistics.median(x),4),
      "paired_p95_nearest_rank_delta_percent":round(sorted(x)[math.ceil(len(x)*.95)-1],4),
      "wins":sum(v<0 for v in x),"pairs":len(x),
      "a_median_ns_per_operation":round(statistics.median(int(r[m])/(int(r["operations"])*int(r["reps"])) for r in a),4),
      "b_median_ns_per_operation":round(statistics.median(int(r[m])/(int(r["operations"])*int(r["reps"])) for r in b),4)}
def timing(path):
    rows=list(csv.DictReader(path.open()));groups=defaultdict(dict)
    for r in rows:
        key=r["case"],int(r["group"])
        assert r["path"] in PATHS and r["path"] not in groups[key]
        groups[key][r["path"]]=r
    assert len(rows)==288
    by=defaultdict(list)
    for (case,g),rs in sorted(groups.items()):
        assert set(rs)==set(PATHS)
        assert len({tuple(r[m] for m in MATCH) for r in rs.values()})==1
        assert len({r["order"] for r in rs.values()})==1
        by[case].append(rs)
    out=[]
    for c,gs in sorted(by.items()):
        assert len(gs)==12
        paths={p:[g[p] for g in gs] for p in PATHS}
        for i in range(3):
            pos=[g["sorted"]["order"].index(chr(65+i)) for g in gs]
            assert [pos.count(j) for j in range(3)]==[4,4,4]
        assert len({tuple(r[m] for m in MATCH) for g in gs for r in g.values()})==1
        assert all(len({tuple(r[m] for m in METRICS) for r in rs})==1 for rs in paths.values())
        r=gs[0]["sorted"]
        out.append({"case":c,"groups":12,"matched":{m:r[m] if "digest" in m else int(r[m]) for m in MATCH},
            "metrics":{p:{m:int(rs[0][m]) for m in METRICS} for p,rs in paths.items()},
            "indexed_vs_sorted":{m:compare(paths["sorted"],paths["indexed"],m) for m in ("cpu_ns","wall_ns")},
            "indexed_vs_wheel":{m:compare(paths["wheel"],paths["indexed"],m) for m in ("cpu_ns","wall_ns")}})
    assert len(out)==8
    return out

def main():
    runs={name:timing(ROOT/file) for name,file in [("cpu6","host6.csv"),("cpu5","host5.csv"),("cpu6_pretrim","host6-pretrim.csv"),("cpu5_pretrim","host5-pretrim.csv")]}
    for name,rs in runs.items():
        for a,b in zip(runs["cpu6"],rs):assert a["matched"]==b["matched"]
    alloc=defaultdict(dict)
    for r in csv.DictReader((ROOT/"alloc.csv").open()):
        c=r["case"];p=r["path"];assert p in PATHS and p not in alloc[c]
        alloc[c][p]={k:(v if k in ("trace_digest","trim_applied") else int(v)) for k,v in r.items() if k not in ("case","path")}
    assert len(alloc)==8
    mem=[]
    for row in runs["cpu6"]:
        c=row["case"];a=alloc[c];assert set(a)==set(PATHS)
        for p,r in a.items():
            for k in ("operations","emitted","trace_digest","peak_live"):assert r[k]==row["matched"][k]
            assert r["peak_requested_bytes"]>=r["full_requested_bytes"]>=0 and r["post_drop_requested_bytes"]==0
            if p=="indexed":
                assert r["full_slot_capacity"]>=r["peak_live"] and r["full_heap_capacity"]>=r["peak_live"]
                assert r["trim_applied"]=="true" and r["post_trim_requested_bytes"]==0
                assert r["full_vector_backing_bytes"]<=r["full_requested_bytes"] and r["empty_vector_backing_bytes"]<=r["empty_requested_bytes"]
            else:assert r["trim_applied"]=="false" and r["post_trim_requested_bytes"]==r["empty_requested_bytes"]
        mem.append({"case":c,"requested_heap":a,
          "indexed_vs_sorted_peak_delta_percent":round((a["indexed"]["peak_requested_bytes"]/a["sorted"]["peak_requested_bytes"]-1)*100,4),
          "indexed_vs_wheel_peak_delta_percent":round((a["indexed"]["peak_requested_bytes"]/a["wheel"]["peak_requested_bytes"]-1)*100,4)})
    (ROOT/"summary.json").write_text(json.dumps({"schema_version":1,"scope":"original stable logical tick queue storage, host only, no game timing",
        "timing":"paired thread CPU/wall nanoseconds; nearest-rank p95 of 12 is observed max; whole repeated batch operations including advance",
        "allocation":"separate queue-only System requested live/peak bytes; realloc measured final requested size, not transient allocator overhead/RSS",
        "final_rows":576,"prior_rows":576,"timing_results":runs,"allocation_results":mem},indent=2)+"\n")
if __name__=="__main__":main()
