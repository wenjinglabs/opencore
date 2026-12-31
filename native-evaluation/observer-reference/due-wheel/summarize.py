#!/usr/bin/env python3
"""Exact matched observer-wheel evidence; no game data."""
import csv,json,math,statistics
from collections import defaultdict
from pathlib import Path
ROOT=Path(__file__).resolve().parent/"results"
PATHS=("full","fixed_active","adaptive","due_bits","due_full_word")
MATCH=("nodes","ticks","start_clock","edits","edit_overflows","edges","nonempty_edge_steps","final_digest","exact_order_digest")
STABLE=("visits","backing_bytes","inline_bytes")
def compare(a,b,m):
    ratios=[(int(y[m])/int(x[m])-1)*100 for x,y in zip(a,b)]
    return {"paired_median_delta_percent":round(statistics.median(ratios),4),
      "paired_p95_nearest_rank_delta_percent":round(sorted(ratios)[math.ceil(len(ratios)*.95)-1],4),
      "wins":sum(x<0 for x in ratios),"pairs":len(ratios),
      "a_median_ns_per_tick":round(statistics.median(int(r[m])/int(r["ticks"]) for r in a),4),
      "b_median_ns_per_tick":round(statistics.median(int(r[m])/int(r["ticks"]) for r in b),4)}
def read(path):
    rows=list(csv.DictReader(path.open()));assert len(rows)==350
    groups=defaultdict(dict)
    for r in rows:
        k=r["case"],int(r["group"])
        assert r["path"] in PATHS and r["path"] not in groups[k]
        groups[k][r["path"]]=r
    cases=defaultdict(list)
    for (c,g),rs in sorted(groups.items()):
        assert set(rs)==set(PATHS)
        assert len({tuple(r[k] for k in MATCH) for r in rs.values()})==1
        assert len({r["order"] for r in rs.values()})==1
        for p in PATHS[3:]:assert rs[p]["visits"]==rs[p]["edges"]
        assert int(rs["full"]["visits"])==int(rs["full"]["ticks"])*int(rs["full"]["nodes"])
        cases[c].append(rs)
    out=[]
    for c,gs in sorted(cases.items()):
        assert len(gs)==10
        by={p:[g[p] for g in gs] for p in PATHS}
        for i in range(5):
            positions=[g["full"]["order"].index(chr(65+i)) for g in gs]
            assert [positions.count(j) for j in range(5)]==[2]*5
        assert len({tuple(r[k] for k in MATCH) for g in gs for r in g.values()})==1
        assert all(len({tuple(r[k] for k in STABLE) for r in b})==1 for b in by.values())
        r=gs[0]["full"]
        out.append({"case":c,"groups":10,"matched":{k:r[k] if "digest" in k else int(r[k]) for k in MATCH},
          "storage_and_visits":{p:{k:int(b[0][k]) for k in STABLE} for p,b in by.items()},
          "comparisons":{p:{base:{m:compare(by[base],by[p],m) for m in ("cpu_ns","wall_ns")} for base in PATHS[:3]} for p in PATHS[3:]},
          "full_word_vs_bits":{m:compare(by["due_bits"],by["due_full_word"],m) for m in ("cpu_ns","wall_ns")}})
    assert len(out)==7
    return out
def main():
    runs={name:read(ROOT/file) for name,file in [("cpu5","host5.csv"),("cpu8","host8.csv"),("cpu5_word_scan_trial","host5-word-scan-trial.csv"),("cpu8_word_scan_trial","host8-word-scan-trial.csv")]}
    for rs in runs.values():
        for a,b in zip(runs["cpu5"],rs):assert a["matched"]==b["matched"]
    for a,b in zip(runs["cpu5"],runs["cpu8"]):assert a["storage_and_visits"]==b["storage_and_visits"]
    (ROOT/"summary.json").write_text(json.dumps({"schema_version":1,"scope":"isolated original watched boolean pulse model, no coupled gameplay",
        "timing":"thread CPU/wall; paired medians and worst nearest-rank p95 of10; no frame timing",
        "memory":"logical Vec capacities plus separate inline structs; not RSS",
        "final_rows":700,"prior_trial_rows":700,"runs":runs},indent=2)+"\n")
if __name__=="__main__":main()
