#!/usr/bin/env python3
"""Verify exact compaction phase/tail parity, two-affinity timings and memory."""
import csv,json,math,statistics
from collections import defaultdict
from pathlib import Path
ROOT=Path(__file__).resolve().parent/"results"
MATCH=("peak","initial_live","phase_ops","phase_emitted","phase_digest","phase_clock","phase_live","tail_ops","tail_emitted","tail_digest")
STABLE=("before_vector_bytes","after_vector_bytes","phase_end_vector_bytes","before_slots","after_slots","phase_end_slots","compact_peak_vector_bytes")
def rank(x):return sorted(x)[math.ceil(len(x)*.95)-1]
def delta(a,b,m,include_compact):
    base=[int(r["phase_"+m]) for r in a]
    cand=[int(r["phase_"+m])+(int(r["compact_"+m]) if include_compact else 0) for r in b]
    z=[(y/x-1)*100 for x,y in zip(base,cand)]
    return {"paired_median_delta_percent":round(statistics.median(z),4),"paired_p95_nearest_rank_delta_percent":round(rank(z),4),
        "wins":sum(v<0 for v in z),"pairs":len(z),"a_median_ns":statistics.median(base),"b_median_ns":statistics.median(cand)}
def read(path):
    rows=list(csv.DictReader(path.open()));assert len(rows)==144
    groups=defaultdict(dict)
    for r in rows:
        k=r["case"],int(r["pair"]);assert r["path"] in ("retain","compact") and r["path"] not in groups[k];groups[k][r["path"]]=r
    by=defaultdict(list)
    for(c,g),rs in sorted(groups.items()):
        assert set(rs)=={"retain","compact"} and len({tuple(r[k] for k in MATCH) for r in rs.values()})==1
        assert rs["retain"]["order"]==rs["compact"]["order"]
        assert int(rs["retain"]["compact_cpu_ns"])==int(rs["retain"]["compact_wall_ns"])==0
        by[c].append(rs)
    out=[]
    for c,gs in sorted(by.items()):
        assert len(gs)==12 and sum(g["retain"]["order"]=="AB" for g in gs)==6
        a=[g["retain"] for g in gs];b=[g["compact"] for g in gs]
        assert len({tuple(r[k] for k in MATCH) for g in gs for r in g.values()})==1
        assert len({tuple(r[k] for k in STABLE) for r in a})==len({tuple(r[k] for k in STABLE) for r in b})==1
        s={p:{k:int(rs[0][k]) for k in STABLE} for p,rs in [("retain",a),("compact",b)]}
        assert s["retain"]["before_vector_bytes"]==s["compact"]["before_vector_bytes"]
        assert s["compact"]["compact_peak_vector_bytes"]==s["compact"]["before_vector_bytes"]+s["compact"]["after_vector_bytes"]
        result={"case":c,"pairs":12,"matched":{k:a[0][k] if "digest" in k else int(a[0][k]) for k in MATCH},
          "backing":s,"compaction_absolute":{m:{"median_ns":statistics.median(int(r["compact_"+m]) for r in b),"p95_nearest_rank_ns":rank([int(r["compact_"+m]) for r in b])} for m in ("cpu_ns","wall_ns")}}
        # No-phase case has only compaction, no meaningful baseline work
        # speedup ratio. Retain raw times but do not summarize as percentage.
        if result["matched"]["phase_ops"]>0:
            result["phase_only"]={m:delta(a,b,m,False) for m in ("cpu_ns","wall_ns")}
            result["including_compaction"]={m:delta(a,b,m,True) for m in ("cpu_ns","wall_ns")}
        out.append(result)
    assert len(out)==6
    return out
def alloc(path,timing):
    out=defaultdict(dict)
    for r in csv.DictReader(path.open()):
        c=r["case"];p=r["path"];assert p not in out[c]
        out[c][p]={k:v if "digest" in k else int(v) for k,v in r.items() if k not in ("case","path")}
    assert len(out)==6
    result=[]
    for t in timing:
        c=t["case"];g=out[c];assert set(g)=={"retain","compact"}
        a,b=g["retain"],g["compact"]
        for r in g.values():
            for k in ("initial_live","phase_ops","phase_emitted","phase_digest","phase_live"):assert r[k]==t["matched"][k]
            assert r["net_after_drop_requested"]==0
        assert a["before_requested"]==b["before_requested"] and a["setup_peak_requested"]==b["setup_peak_requested"]
        assert b["compaction_peak_requested"]==b["before_requested"]+b["after_vector_bytes"]
        assert b["before_requested"]-b["after_requested"]==b["before_vector_bytes"]-b["after_vector_bytes"]
        assert b["before_requested"]-b["before_vector_bytes"]==b["after_requested"]-b["after_vector_bytes"]
        assert b["compaction_allocations"]==2 and b["compaction_reallocations"]==0
        assert a["compaction_allocations"]==0 and a["compaction_reallocations"]==0
        result.append({"case":c,"requested_backing":g,
          "requested_bytes_reclaimed":b["before_requested"]-b["after_requested"],
          "requested_reduction_percent":round((1-b["after_requested"]/b["before_requested"])*100,4)})
    return result
def main():
    timings={name:read(ROOT/f) for name,f in [("cpu6","host6.csv"),("cpu5","host5.csv"),("cpu6_map_lookup_trial","host6-map-lookup-trial.csv"),("cpu5_map_lookup_trial","host5-map-lookup-trial.csv")]}
    for t in timings.values():
        for a,b in zip(t,timings["cpu6"]):assert (a["matched"],a["backing"])==(b["matched"],b["backing"])
    m=alloc(ROOT/"alloc.csv",timings["cpu6"]);assert m==alloc(ROOT/"alloc-map-lookup-trial.csv",timings["cpu6"])
    (ROOT/"summary.json").write_text(json.dumps({"schema_version":1,"scope":"optional exact live queue compaction host only",
        "timing":"paired CPU/wall in phase alone and including explicit compaction; p95 of12 = worst ratio; no-phase absolute only",
        "backing":"exact Vec capacity + unchanged existing key map; separate actual System requested heap accounting, not physical RSS",
        "final_rows":288,"prior_trial_rows":288,"timings":timings,"allocation":m},indent=2)+"\n")
if __name__=="__main__":main()
