#!/usr/bin/env python3
"""Private, strict typed-state registry / native section roundtrip."""
import argparse
from collections import Counter
import json
import pathlib
import subprocess
from adapter import read_section, Invalid, check, CELLS, no_dups

MAX_EXPANDED=2*1024*1024
REASONS={"unknown_id","property_keys","property_value","malformed_line"}
def canonical(entry):
    return entry["id"]+"".join("\t"+k+"="+v for k,v in sorted(entry["properties"].items()))
def exact_metadata(actual, expected):
    return (type(actual) is dict and actual.keys()==expected.keys()
            and all(type(actual[k]) is type(v) and actual[k]==v for k,v in expected.items()))

def invalid_constant(_):
    raise Invalid("nonfinite native metadata")

def execute(section, binary):
    p=section["palette"];states=section["states"]
    origin="MCSR1\t"+"\t".join(map(str,section["origin"]))
    # Account for the entire expanded UTF-8 request before constructing ANY
    # canonical rows. A small palette state can be repeated 4096 times.
    counts=Counter(states)
    total=len(origin.encode("utf-8"))+1
    for i,n in counts.items():
        entry=p[i]
        line_bytes=len(entry["id"].encode("utf-8"))+sum(2+len(k.encode("utf-8"))+len(v.encode("utf-8"))
                 for k,v in entry["properties"].items())
        total+=(line_bytes+1)*n
        check(total<=MAX_EXPANDED,"expanded protocol limit")
    # Do not expand unused entries. Rows share immutable palette strings.
    palette={i:canonical(p[i]) for i in counts}
    rows=[palette[i] for i in states]
    request="\n".join([origin]+rows)+"\n"
    result=subprocess.run([str(binary.resolve(strict=True))],input=request,text=True,capture_output=True,
        timeout=15,encoding="utf-8",errors="strict")
    check(len(result.stdout.encode("utf-8"))<=MAX_EXPANDED+4096,"native response limit")
    check(result.stdout.endswith("\n") and "\r" not in result.stdout,"native response framing")
    lines=result.stdout.split("\n")[:-1]
    check(bool(lines),"missing native response")
    meta=json.loads(lines[0],object_pairs_hook=no_dups,parse_constant=invalid_constant)
    check(type(meta) is dict,"bad native response")
    base={"schema_version":1,"status":"rejected","scope":"typed_storage_roundtrip_only_not_gameplay",
          "section_cells":CELLS,"native_state_version":1}
    if result.returncode==2 and meta.get("status")=="unsupported":
        check(set(meta)=={"status","cells_rejected"} and type(meta["cells_rejected"]) is int
              and 1<=meta["cells_rejected"]<=CELLS and len(lines)==meta["cells_rejected"]+1,"native reject metadata")
        seen=set();reasons=Counter();ids=Counter();states_rejected=Counter()
        for line in lines[1:]:
            f=line.split("\t");check(len(f)==2 and f[0].isascii() and f[0].isdigit(),"native reject row")
            i=int(f[0]);check(str(i)==f[0] and 0<=i<CELLS and i not in seen and f[1] in REASONS,"native reject index")
            seen.add(i);reasons[f[1]]+=1;entry=p[states[i]]
            ids[entry["id"]]+=1;states_rejected[(entry["id"],f[1])]+=1
        base.update(reason="unsupported_typed_state",cells_rejected=len(seen),unsupported_ids=dict(sorted(ids.items())),
                    rejection_reasons=dict(sorted(reasons.items())),
                    unsupported_by_id_reason=[{"id":name,"reason":why,"cells":n} for (name,why),n in sorted(states_rejected.items())])
        return base
    expected={"status":"pass","scope":"typed_storage_only","registry_version":1,"registry_states":72,
              "section_cells_verified":4096,"state_bytes":4096,"save_roundtrip_bytes":4120,
              "distinct_states":len(set(rows))}
    check(result.returncode==0 and exact_metadata(meta,expected),"typed native roundtrip failed")
    # Independent exact comparison: never trust summary without all 4096
    # decoded canonical rows and the signed world-space section origin.
    check(lines[1:]==[origin]+rows,"decoded property/coordinate mismatch")
    base.update(status="pass",distinct_states=expected["distinct_states"],state_bytes=4096,save_roundtrip_bytes=4120,
                section_cells_verified=4096,origin_preserved=True,original_properties_exact=True)
    return base

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--section",required=True,type=pathlib.Path,help="private complete section JSON")
    p.add_argument("--typed-bin",required=True,type=pathlib.Path,help="compiled state_main.rs binary")
    a=p.parse_args();r={"status":"rejected","scope":"typed_storage_roundtrip_only_not_gameplay"}
    try:r=execute(read_section(a.section),a.typed_bin)
    except (OSError,ValueError,Invalid,subprocess.SubprocessError,UnicodeError,RecursionError):
        # No raw data, paths, or stderr in public summary.
        r["reason"]="invalid_section_or_native_protocol"
    print(json.dumps(r,ensure_ascii=True,sort_keys=True))
    return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
