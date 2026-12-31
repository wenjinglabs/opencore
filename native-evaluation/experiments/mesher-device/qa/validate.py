#!/usr/bin/env python3
"""Validate standalone padding A/B report structurally; not device attestation."""
import argparse
import json
import pathlib
import statistics
import sys

LIMIT = 65536
MAX_U64 = (1 << 64) - 1
DIGESTS = dict(zip(
    [f"f{i}_{scene}" for i in (4,0,3) for scene in ("all_loaded","mixed_75pct_full","isolated","one_west_missing")],
    ("d03f3cb1833d06a5","4ba3f60c7ba747b5","4b59845c19d3f125","04a126474a2e26a5",
     "d535bb2d450a7725","4346702f448ac0e5","dba59829d4cd0325","653ab4fcd0e61725",
     "7e11e2185e9dfd25","d9cbaf0d7ac76499","468529f4e4a11025","3b429fb849a02d25"),
))

def require(condition, message):
    # Explicit runtime check even when Python disables assertions.
    if not condition:
        raise ValueError(message)

def object_pairs(pairs):
    out = {}
    for k,v in pairs:
        require(k not in out, "duplicate JSON key")
        out[k] = v
    return out

def invalid_constant(value):
    raise ValueError("nonfinite JSON constant")

def fields(obj, names, context):
    require(type(obj) is dict and obj.keys() == set(names), f"{context}: invalid field set")

def positive(v, context):
    require(type(v) is int and 0 < v <= MAX_U64, f"{context}: expected positive u64")

def read_report(path):
    # Read at most limit+1 bytes, eliminating a stat/read size race.
    with path.open("rb") as f:
        raw=f.read(LIMIT+1)
    require(len(raw)<=LIMIT, "oversize report")
    return json.loads(raw.decode("utf-8"), object_pairs_hook=object_pairs,
                      parse_constant=invalid_constant)

def validated_rows(r, host=False):
    expected={
        "schema_version":1, "status":"ok", "kind":"standalone_padding_cpu",
        "target_arch":"x86_64" if host else "aarch64",
        "target_os":"linux" if host else "android",
        "upstream":"97dd36553a67cbd7af3038603464f7725b9efaa0",
        "a_blob":"9c87aecdaed8b44b4f7e5f913294019a64f7a120",
        "b_blob":"caeadad09079723b769e2595a7cfe124b92679ec",
        "clock":"thread_cpu_ns","oracle_cases":7680,"oracle_cells_per_variant":61440000,
    }
    fields(r, set(expected)|{"profile","elapsed_wall_ms","results"}, "report")
    for k,v in expected.items():
        require(type(r[k]) is type(v) and r[k]==v, f"incorrect {k}")
    require(type(r["profile"]) is str and r["profile"] in ("quick","full"), "unsupported profile")
    n,reps=(6,192) if r["profile"]=="quick" else (12,1024)
    positive(r["elapsed_wall_ms"], "elapsed_wall_ms")
    d=DIGESTS.copy()
    results=r["results"]
    require(type(results) is list and len(results)==len(d), "incorrect result count")
    rows=["id,pairs,median_a_us,median_b_us,median_paired_cpu_delta_pct,b_faster"]
    total=0
    for idx,item in enumerate(results):
        fields(item, {"id","oracle_ok","output_digest_hex","padded_cells","section_fills","samples"},
               f"result {idx}")
        ident=item["id"]
        require(type(ident)is str and ident in d, f"unknown or duplicate result id at index {idx}")
        require(item["oracle_ok"] is True and item["output_digest_hex"]==d.pop(ident),"oracle/digest mismatch")
        require(type(item["section_fills"])is int and item["section_fills"]==reps, "incorrect section_fills")
        require(type(item["padded_cells"])is int and item["padded_cells"]==8000, "incorrect padded_cells")
        samples=item["samples"]
        require(type(samples)is list and len(samples)==n, "incorrect sample count")
        pairs=[]
        for i,v in enumerate(samples):
            fields(v, {"order","a_ns","b_ns"}, f"{ident} sample {i}")
            require(v["order"]==["AB","BA"][i%2], "incorrect AB/BA order")
            positive(v["a_ns"], "a_ns")
            positive(v["b_ns"], "b_ns")
            total+=v["a_ns"]+v["b_ns"]
            pairs.append((v["a_ns"]/reps/1000,v["b_ns"]/reps/1000))
        x,y=zip(*pairs)
        med=statistics.median
        rows.append(f"{ident},{n},{med(x):.3f},{med(y):.3f},{100*med(b/a-1 for a,b in pairs):+.2f},{sum(b<a for a,b in pairs)}")
    require(not d, "missing result ids")
    # The actual CLI times one thread's batches serially. Its encompassing monotonic
    # wall timer reports floor(ms); allow truncation by one millisecond.
    require(total <= (r["elapsed_wall_ms"]+1)*1_000_000, "serial CPU sample sum exceeds wall time")
    return rows

def main():
    p=argparse.ArgumentParser(__doc__)
    p.add_argument("report",type=pathlib.Path)
    p.add_argument("--host",action="store_true")
    a=p.parse_args()
    try:
        rows=validated_rows(read_report(a.report),a.host)
    except (OSError,ValueError,RecursionError) as e:
        # Never produce a partial CSV on validation failure.
        print(f"invalid report: {e}",file=sys.stderr)
        return 1
    print("\n".join(rows))
    return 0

if __name__=="__main__":
    raise SystemExit(main())
