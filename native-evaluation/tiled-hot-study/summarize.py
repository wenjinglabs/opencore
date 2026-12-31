#!/usr/bin/env python3
"""Exact paired raw checks and storage-only summaries."""
import csv,json,math,statistics
from pathlib import Path
from collections import defaultdict
ROOT=Path(__file__).resolve().parent/"results"
PATHS=("dense","whole_uniform","tile256","tile1024","tile4096")
MATCH=("operations","reads","misses","changes","noops","digest","final_digest")
STABLE=("payload_bytes","metadata_bytes","peak_payload_bytes","pages","intern_entries","decode_scratch_bytes","copies","copied_bytes")
SIZE=dict(dense=4096,whole_uniform=4096,tile256=256,tile1024=1024,tile4096=4096)
def comparison(a,b,m):
    pairs=[(int(y[m])/int(x[m])-1)*100 for x,y in zip(a,b)]
    return {"paired_median_delta_percent":round(statistics.median(pairs),4),
        "paired_p95_nearest_rank_delta_percent":round(sorted(pairs)[math.ceil(len(pairs)*.95)-1],4),
        "wins":sum(z<0 for z in pairs),"pairs":len(pairs),
        "a_median_ns_per_operation":round(statistics.median(int(x[m])/int(x["operations"]) for x in a),4),
        "b_median_ns_per_operation":round(statistics.median(int(x[m])/int(x["operations"]) for x in b),4)}
def process(path):
    groups=defaultdict(dict)
    for r in csv.DictReader(path.open()):
        k=(r["layout"],r["case"],int(r["group"]))
        assert r["path"] not in groups[k] and r["path"] in PATHS
        groups[k][r["path"]]=r
    assert len(groups)==120
    cases=defaultdict(list)
    for (layout,case,g),rows in sorted(groups.items()):
        assert set(rows)==set(PATHS)
        assert len({tuple(r[m] for m in MATCH) for r in rows.values()})==1
        assert len({r["order"] for r in rows.values()})==1
        for p,r in rows.items():
            size=SIZE[p]
            assert int(r["payload_bytes"])==int(r["pages"])*size*2
            assert int(r["peak_payload_bytes"])==int(r["payload_bytes"])<=216*8192
            assert int(r["metadata_bytes"])<=2*1024*1024
            assert int(r["copied_bytes"])==int(r["copies"])*size*2
        cases[layout,case].append(rows)
    result=[]
    for (layout,case),gs in sorted(cases.items()):
        assert len(gs)==10
        by={p:[g[p] for g in gs] for p in PATHS}
        for p in range(5):
            positions=[g["dense"]["order"].index(chr(65+p)) for g in gs]
            assert [positions.count(i) for i in range(5)]==[2]*5
        assert len({tuple(r[m] for m in MATCH) for g in gs for r in g.values()})==1
        assert all(len({tuple(r[m] for m in STABLE) for r in rows})==1 for rows in by.values())
        d=gs[0]["dense"]
        result.append({"layout":layout,"case":case,"groups":len(gs),
            "matched":{m:d[m] if "digest" in m else int(d[m]) for m in MATCH},
            "storage":{p:{m:int(rows[0][m]) for m in STABLE} for p,rows in by.items()},
            "paths_vs_dense":{p:{m:comparison(by["dense"],by[p],m) for m in ("cpu_ns","wall_ns")} for p in PATHS[1:]},
            "tile_paths_vs_whole_uniform":{p:{m:comparison(by["whole_uniform"],by[p],m) for m in ("cpu_ns","wall_ns")} for p in PATHS[2:]}})
    return result
def main():
    a=process(ROOT/"host6.csv");b=process(ROOT/"host5.csv")
    for x,y in zip(a,b):
        assert (x["layout"],x["case"],x["matched"],x["storage"])==(y["layout"],y["case"],y["matched"],y["storage"])
    (ROOT/"summary.json").write_text(json.dumps({"schema_version":1,
        "scope":"original fixed typed section storage only, no actual game/owner/renderer",
        "timing":"paired CPU/wall; nearest rank p95 of 10 ratios is worst; two x86_64 CPU affinities, noisy tails",
        "memory":"logical payload backing + separately charged fixed metadata capacity; excludes external source data, RSS/allocator overhead",
        "rows":1200,"cpu6":a,"cpu5":b},indent=2)+"\n")
if __name__=="__main__":main()
