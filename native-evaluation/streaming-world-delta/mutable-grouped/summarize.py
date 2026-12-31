#!/usr/bin/env python3
"""Verify mutable SWD1 paired exact wire/state and requested backing."""
import csv,json,math,statistics
from pathlib import Path
from collections import defaultdict
ROOT=Path(__file__).resolve().parent/"results"
MATCH=("initial_entries","operations","changes","noops","rejects","reads","work_digest","final_digest","wire_len","wire_crc","final_entries")
STABLE=("initial_backing","final_backing","final_meta_bytes","final_local_bytes","final_local_capacity","final_section_capacity")
def compare(a,b,m):
    ratios=[(int(y[m])/int(x[m])-1)*100 for x,y in zip(a,b)]
    return {"paired_median_delta_percent":round(statistics.median(ratios),4),
        "paired_p95_nearest_rank_delta_percent":round(sorted(ratios)[math.ceil(len(ratios)*.95)-1],4),
        "wins":sum(x<0 for x in ratios),"pairs":len(ratios),
        "a_median_ns_per_operation":round(statistics.median(int(r[m])/int(r["operations"]) for r in a),4),
        "b_median_ns_per_operation":round(statistics.median(int(r[m])/int(r["operations"]) for r in b),4)}
def read(path):
    rows=list(csv.DictReader(path.open()));assert len(rows)==360
    groups=defaultdict(dict)
    for r in rows:
        k=r["case"],int(r["pair"]);assert r["path"] not in groups[k] and r["path"] in ("flat","grouped");groups[k][r["path"]]=r
    cases=defaultdict(list)
    for(c,g),rs in sorted(groups.items()):
        assert set(rs)=={"flat","grouped"}
        assert len({tuple(r[k] for k in MATCH) for r in rs.values()})==1
        assert rs["flat"]["order"]==rs["grouped"]["order"]
        cases[c].append(rs)
    out=[]
    for c,gs in sorted(cases.items()):
        assert len(gs)==12 and sum(g["flat"]["order"]=="AB" for g in gs)==6
        a=[g["flat"] for g in gs];b=[g["grouped"] for g in gs]
        assert len({tuple(r[k] for k in MATCH) for g in gs for r in g.values()})==1
        assert len({tuple(r[k] for k in STABLE) for r in a})==len({tuple(r[k] for k in STABLE) for r in b})==1
        storage={p:{k:int(rs[0][k]) for k in STABLE} for p,rs in [("flat",a),("grouped",b)]}
        for s in storage.values():assert s["final_backing"]==s["final_meta_bytes"]+s["final_local_bytes"]
        assert storage["flat"]["final_local_bytes"]==storage["flat"]["final_local_capacity"]*16
        assert storage["grouped"]["final_local_bytes"]==storage["grouped"]["final_local_capacity"]*4
        assert storage["grouped"]["final_meta_bytes"]==storage["grouped"]["final_section_capacity"]*32
        assert int(a[0]["wire_len"])==108+12*int(a[0]["final_entries"])
        out.append({"case":c,"pairs":12,"matched":{k:a[0][k] if "digest" in k or "crc" in k else int(a[0][k]) for k in MATCH},
            "storage":storage,"timing":{m:compare(a,b,m) for m in ("cpu_ns","wall_ns")}})
    assert len(out)==15
    return out
def main():
    a=read(ROOT/"host5.csv");b=read(ROOT/"host8.csv")
    for x,y in zip(a,b):assert (x["matched"],x["storage"])==(y["matched"],y["storage"])
    alloc=defaultdict(dict)
    for r in csv.DictReader((ROOT/"alloc.csv").open()):
        c=r["case"];p=r["path"];assert p not in alloc[c]
        alloc[c][p]={k:v if "digest" in k else int(v) for k,v in r.items() if k not in ("case","path")}
    assert len(alloc)==13
    memory=[]
    for t in a:
        c=t["case"]
        if c not in alloc:assert c in ("materialize128","wire_roundtrip128");continue
        g=alloc[c];assert set(g)=={"flat","grouped"}
        for p,r in g.items():
            for k in ("operations","work_digest"):assert r[k]==t["matched"][k]
            assert r["final_requested"]==t["storage"][p]["final_backing"]
            assert r["initial_requested"]==t["storage"][p]["initial_backing"]
            assert r["final_metadata"]==t["storage"][p]["final_meta_bytes"] and r["final_local"]==t["storage"][p]["final_local_bytes"]
            assert r["work_peak_requested"]>=max(r["initial_requested"],r["final_requested"]) and r["net_after_drop"]==0
        memory.append({"case":c,"requested_backing":g,
            "peak_delta_percent":round((g["grouped"]["work_peak_requested"]/g["flat"]["work_peak_requested"]-1)*100,4)})
    caps=[]
    for r in csv.DictReader((ROOT/"cap.csv").open()):
        x={k:v if k in ("path","encode_status") else int(v) for k,v in r.items()}
        assert x["accepted_entries"]+1==x["revision"] and x["backing_bytes"]<=x["cap_bytes"] and x["accepted_entries"]<=128*x["distribution"]
        caps.append(x)
    assert len(caps)==30
    p=list(csv.DictReader((ROOT/"prepared-alloc.csv").open()));assert len(p)==1;p={k:int(v) for k,v in p[0].items()}
    assert p["commits"]==p["final_entries"]==16384 and p["commit_allocs"]==p["commit_reallocs"]==p["net_after_drop"]==0
    (ROOT/"summary.json").write_text(json.dumps({"schema_version":1,"scope":"original SWD1 mutable delta data structure only, not game/disk",
        "timing":"paired CPU/wall medians; nearest rank p95 of12 is worst; two affinities",
        "memory":"actual requested heap bytes for edits and growth; logical backing includes meta/local, excludes external input/RSS",
        "rows":720,"cpu5":a,"cpu8":b,"allocation":memory,"cap_prefixes":caps,"prepared_allocation":p},indent=2)+"\n")
if __name__=="__main__":main()
