#!/usr/bin/env python3
"""Independently validate/export statistics from RendererBench 0.1 Android reports.

This checks self-reported structure and pinned synthetic fixture output, not physical device identity or measured time authenticity. Legacy CSV has no device provenance.
"""
import argparse
import csv
import json
import pathlib
import statistics
import sys
import tempfile
import unicodedata
from collections import defaultdict

import padding_validate as pad
import sides_validate as sides

HERE = pathlib.Path(__file__).resolve().parent
REF = HERE / "reference"
LIMIT = 512 * 1024
ORDERS = {"ABC", "ACB", "BAC", "BCA", "CAB", "CBA"}
SIDES_UPSTREAM = "97dd36553a67cbd7af3038603464f7725b9efaa0"
SIDES_HARNESS = "c2b9cd15ad27ff8f969a50ddf0ed942f1a9edeaecebd28deeee01f1e8c6f20cf"
EXPECTED_ORACLE = {"mask_triples": 2_315_264,
                   "view_and_every_triples": 98_304, "mixed_fixture_triples": 14_000}
REFS = {(42,32000): REF / "mesher-device/sides-android/host-quick.csv",
        (42,64000): REF / "mesher-device/sides-android/host-quick-32.csv",
        (168,512000): REF / "mesher-followup/sides/host.csv"}
U64 = (1 << 64) - 1
I64 = (1 << 63) - 1

def need(ok, why):
    if not ok: raise ValueError(why)

def fieldset(obj, names, where):
    need(type(obj) is dict and set(obj)==set(names.split()), f"{where}: unexpected/missing fields")

def num(x, lo, hi, where):
    need(type(x) is int and lo<=x<=hi, f"{where}: integer not in {lo}..{hi}")
    return x

def string(x, cap, where):
    need(type(x) is str and 0<len(x)<=cap and not any(unicodedata.category(c) in ("Cc","Cs") for c in x), f"{where}: invalid text")

def load(path):
    with path.open("rb") as f:
        raw=f.read(LIMIT+1)
    need(len(raw)<=LIMIT,"report exceeds 512 KiB")
    return json.loads(raw.decode("utf-8"),object_pairs_hook=pad.object_pairs,parse_constant=pad.invalid_constant)

def load_sides_text(text):
    # Reuse the verified historical strict CSV parser, including its 128 KiB cap.
    need(type(text) is str and len(text)<=sides.MAX_BYTES,"invalid Sides CSV field")
    with tempfile.TemporaryDirectory(prefix="renderer-report-") as tmp:
        p=pathlib.Path(tmp)/"sides.csv"; raw=text.encode("utf-8")
        need(len(raw)<=sides.MAX_BYTES,"Sides CSV exceeds 128 KiB")
        p.write_bytes(raw)
        return sides.load(p)

def sides_rows(rows, legacy=False, profile=None):
    queries={sides.number(r["queries"],1,512000) for r in rows.values()}
    need(len(queries)==1,"inconsistent Sides per-row queries")
    key=(len(rows),next(iter(queries)))
    if legacy:
        need(key in REFS,"not a known 16×6, 32×6, or 256×24 legacy profile")
    else:
        need(key=={"quick":(42,32000),"full":(168,512000)}[profile],"Sides workload does not match APK profile")
    reference=sides.load(REFS[key])
    sides.compare(rows,reference)
    if not legacy: need(list(rows)==list(reference),"Sides row emission order differs from APK")
    return key

def med(xs): return statistics.median(xs)

def per_workload(points, name, ops):
    # Paired deltas are medians of per-group ratios, not ratios of medians.
    a=[p[0] for p in points]; b=[p[1] for p in points]
    out={"case":name,"groups":len(points),"operations_per_group":ops,
         "median_cpu_ns_per_operation":{"a":med(a)/ops,"b":med(b)/ops},
         "paired_delta_pct":{"b_vs_a":100*med((y/x)-1 for x,y in zip(a,b))},
         "groups_faster":{"b_vs_a":sum(y<x for x,y in zip(a,b))}}
    if len(points[0])==3:
        c=[p[2] for p in points]
        out["median_cpu_ns_per_operation"]["c"]=med(c)/ops
        out["paired_delta_pct"].update(c_vs_a=100*med(y/x-1 for x,y in zip(a,c)),
                                       c_vs_b=100*med(y/x-1 for x,y in zip(b,c)))
        out["groups_faster"].update(c_vs_a=sum(y<x for x,y in zip(a,c)),
                                     c_vs_b=sum(y<x for x,y in zip(b,c)))
    return out

def summarize_padding(bench, host):
    # Existing exact source/fixture IDs, all digests, operations, AB/BA order, i64/u64 ranges
    # and onboard wall timer sanity verified before collecting any performance summary.
    pad.validated_rows(bench, host=host)
    out=[]; total=0
    for r in bench["results"]:
        points=[(num(s["a_ns"],1,I64,"APK a_ns"), num(s["b_ns"],1,I64,"APK b_ns")) for s in r["samples"]]
        total+=sum(sum(p) for p in points)
        out.append(per_workload(points,r["id"],r["section_fills"]))
    return out,total

def summarize_sides(rows):
    out=[];total=0;by=defaultdict(list)
    for key,r in rows.items():
        p=tuple(sides.number(r[k],1) for k in ("a_thread_ns","b_thread_ns","c_thread_ns"))
        total+=sum(p);by[key[0]].append(p)
    for name,points in by.items():
        ops=next(sides.number(r["queries"],1) for (case,_),r in rows.items() if case==name)
        out.append(per_workload(points,name,ops))
    return out,total

def validate(r, *, host=False, allow_non_cool=False):
    # Outer envelope exact for APK v0.1.0. Host use is opt-in and remains labelled as host.
    fieldset(r,"report_schema_version app_version report_valid interrupted_foreground profile suite device thermal_status_start thermal_status_end benchmark elapsed_wall_ms","mobile envelope")
    num(r["report_schema_version"],1,1,"report_schema_version")
    need(type(r["app_version"]) is str and r["app_version"]=="0.1.0","wrong APK version")
    need(r["report_valid"] is True and r["interrupted_foreground"] is False,"invalid or interrupted report")
    suite=r["suite"];profile=r["profile"]
    need(type(suite) is str and suite in ("padding","sides"),"unknown suite")
    need(type(profile) is str and profile in ("quick","full"),"unknown profile")
    elapsed=num(r["elapsed_wall_ms"],1,24*60*60*1000,"enclosing elapsed_wall_ms")
    device=r["device"];fieldset(device,"manufacturer model abis android_release api_level","device")
    for k in ("manufacturer","model","android_release"):
        string(device[k],128,k)
    num(device["api_level"],29,1000,"api_level")
    abis=device["abis"]
    need(type(abis)is list and 1<=len(abis)<=16,"invalid device ABI list")
    for a in abis:
        string(a,32,"device ABI")
        need(a.isascii() and all(c.isalnum() or c in "_-." for c in a),"invalid ABI spelling")
    need(len(set(abis))==len(abis),"duplicate ABI")
    need(("x86_64" if host else "arm64-v8a") in abis,"incompatible reported device ABI")
    thermal=(r["thermal_status_start"],r["thermal_status_end"])
    for v in thermal:
        if v is not None: num(v,0,6,"thermal status")
    cool=thermal==(0,0)
    b=r["benchmark"]
    need(type(b)is dict and b.get("profile")==profile,"native and outer profiles disagree")
    arch="x86_64" if host else "aarch64"; osname="linux" if host else "android"
    if suite=="padding":
        summary,total=summarize_padding(b,host)
        # Native Rust wall timing is encompassed by the Activity wall timing.
        need(b["elapsed_wall_ms"]<=elapsed+1,"native padding wall time exceeds encompassing wall")
        operations="section_fill"
    else:
        fieldset(b,"schema_version status kind target_arch target_os profile clock upstream harness_sha256 elapsed_wall_ms oracle csv","Sides native report")
        for k,v in {"schema_version":1,"status":"ok","kind":"standalone_sides_cpu","target_arch":arch,"target_os":osname,"clock":"thread_cpu_ns","upstream":SIDES_UPSTREAM,"harness_sha256":SIDES_HARNESS}.items():
            need(type(b[k]) is type(v) and b[k]==v,f"incorrect Sides native {k}")
        oracle=b["oracle"];fieldset(oracle,"mask_triples view_and_every_triples mixed_fixture_triples","Sides oracle")
        for k,v in EXPECTED_ORACLE.items():num(oracle[k],v,v,f"Sides oracle {k}")
        # Android decoder expects the native unquoted LF line format and signed-long timings.
        raw=b["csv"]
        need(type(raw) is str and "\r" not in raw and '"' not in raw, "Sides APK CSV must use native unquoted LF rows")
        lines=raw.removesuffix("\n").split("\n")
        need(all(lines),"blank or extra CSV line")
        rows=load_sides_text(raw);sides_rows(rows,profile=profile)
        for row in rows.values():
            for t in ("a_thread_ns","b_thread_ns","c_thread_ns"):
                sides.number(row[t],1,I64)
        summary,total=summarize_sides(rows);operations="query"
        native_wall=num(b["elapsed_wall_ms"],1,U64,"Sides native elapsed_wall_ms")
        need(native_wall<=elapsed+1,"native Sides wall time exceeds enclosing wall")
        need(total<=(native_wall+1)*1_000_000,"serial Sides CPU exceeds native wall")
    need(total<=(elapsed+1)*1_000_000,"serial CPU timing exceeds encompassing wall time")
    # Valid but warm/unknown reports may be inspected by flag; they are excluded from normal comparison.
    comparable=cool and not host
    out={"status":"validated","suite":suite,"profile":profile,"provenance":"host fixture (not phone)" if host else "device self-reported (not attested)",
         "thermal_status_start":thermal[0],"thermal_status_end":thermal[1],"cool_at_endpoints":cool,
         "eligible_for_normal_device_comparison":comparable,"case_count":len(summary),
         "raw_groups":sum(s["groups"] for s in summary),"unit":"thread_cpu_ns per "+operations}
    if comparable or host or allow_non_cool:
        out["summary"]=summary
    else:
        out["note"]="Structurally valid; thermal state nonzero/unavailable. Excluded from normal device comparisons; retry after cooling or use --allow-non-cool to inspect diagnostically."
    return out

def legacy_csv(path):
    rows=sides.load(path);count,queries=sides_rows(rows,legacy=True)
    summary,_=summarize_sides(rows)
    return {"status":"validated","suite":"sides","provenance":"standalone CSV (no device/thermal attestation; not a phone report)",
            "eligible_for_normal_device_comparison":False,"rows":count,"queries_per_group":queries,
            "cycles":queries//2000,"summary":summary}

def main(argv=None):
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("reports",type=pathlib.Path,nargs="+")
    p.add_argument("--host",action="store_true",help="explicitly allow Linux/x86_64 host fixtures, not device measurements")
    p.add_argument("--allow-non-cool",action="store_true",help="include diagnostic timing summaries for warm or unknown thermal endpoints")
    p.add_argument("--legacy-sides-csv",action="store_true",help="separate legacy raw CSV check; 16×6, 32×6 and 256×24, no phone attribution")
    a=p.parse_args(argv)
    try:
        if a.legacy_sides_csv:
            need(not a.host and not a.allow_non_cool,"legacy CSV does not carry host/device/thermal metadata")
            results=[legacy_csv(path) for path in a.reports]
        else:
            results=[validate(load(path),host=a.host,allow_non_cool=a.allow_non_cool) for path in a.reports]
    except (ValueError,OSError,UnicodeError,RecursionError,csv.Error) as e:
        print("invalid report: "+str(e),file=sys.stderr)
        return 1
    # No partial summaries on invalid inputs; stdout is emitted only after all reports validate.
    print(json.dumps(results[0] if len(results)==1 else results,indent=2,ensure_ascii=False,allow_nan=False))
    return 0

if __name__=="__main__": raise SystemExit(main())
