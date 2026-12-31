#!/usr/bin/env python3
"""Validate exact paired results and summarize logical ownership costs."""
import csv,json,statistics,math
from collections import defaultdict
from pathlib import Path
ROOT=Path(__file__).resolve().parent/"results"
STABLE=("operations","loads","misses","digest","final_digest","dirty","a_resident","b_resident","a_meta","b_meta",
        "a_peak","b_peak","a_reserved","b_reserved","a_plan","b_plan","a_commit_meta","b_commit_meta","a_dense","b_dense")
def metrics(rows,m):
    d=[(int(r["b_"+m])/int(r["a_"+m])-1)*100 for r in rows]
    return {"paired_median_delta_percent":round(statistics.median(d),4),
      "paired_p95_nearest_rank_delta_percent":round(sorted(d)[math.ceil(.95*len(d))-1],4),
      "wins":sum(x<0 for x in d),"pairs":len(d),
      "a_median_ns_per_operation":round(statistics.median(int(r["a_"+m])/int(r["operations"]) for r in rows),4),
      "b_median_ns_per_operation":round(statistics.median(int(r["b_"+m])/int(r["operations"]) for r in rows),4)}
def process(path):
    by=defaultdict(list);rows=list(csv.DictReader(path.open()))
    for r in rows:by[r["case"]].append(r)
    assert len(rows)==120 and len(by)==10
    results=[]
    for case,rs in sorted(by.items()):
        assert len(rs)==12 and {int(r["pair"]) for r in rs}==set(range(12))
        assert sum(r["order"]=="AB" for r in rs)==6 and sum(r["order"]=="BA" for r in rs)==6
        assert len({tuple(r[m] for m in STABLE) for r in rs})==1
        r=rs[0];s={m:r[m] if "digest" in m else int(r[m]) for m in STABLE}
        assert s["a_resident"]==s["a_dense"]*8192 and s["b_resident"]==s["b_dense"]*8192
        assert s["a_reserved"]>=s["a_peak"]>=s["a_resident"]
        assert s["b_reserved"]>=s["b_peak"]>=s["b_resident"]
        cap=s["a_resident"]*2+8252
        assert s["a_reserved"]<=cap and s["b_reserved"]<=cap and s["b_plan"]<=cap
        results.append({"case":case,"matched_and_memory":s,"thread_cpu":metrics(rs,"cpu_ns"),"wall":metrics(rs,"wall_ns"),
            "retained_payload_delta_percent":round((s["b_resident"]/s["a_resident"]-1)*100,4),
            "peak_retained_delta_percent":round((s["b_peak"]/s["a_peak"]-1)*100,4),
            "peak_reserved_delta_percent":round((s["b_reserved"]/s["a_reserved"]-1)*100,4)})
    return results
def main():
    r={name:process(ROOT/path) for name,path in [("cpu6","host-paired6.csv"),("cpu5","host-paired5.csv"),("initial_view_trial_cpu6","host-view-trial.csv")]}
    for a,b in zip(r["cpu6"],r["cpu5"]):assert a["matched_and_memory"]==b["matched_and_memory"]
    (ROOT/"summary.json").write_text(json.dumps({"schema_version":1,"scope":"actual original immutable typed owners synthetic profile, host only",
       "timing":"paired median of ratios and nearest-rank p95 of 12 pairs (worst), not device frame timing",
       "memory":"logical heap backing + separately reported metadata, not RSS or GPU; A plan column equals observed reserve on completed full dense loads only",
       "final_results":r},indent=2)+"\n")
if __name__=="__main__":main()
