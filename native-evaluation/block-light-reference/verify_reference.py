#!/usr/bin/env python3
"""Private complete target-section comparison, block light only."""
import argparse
import hashlib
import json
import pathlib
import re
import subprocess
import sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"mc-headless"/"rust-adapter"))
from adapter import validate, Invalid, check, no_dups
PHASES=["open","blocked","removed","restart_removed"]
ORIGIN=[0,192,0]
BLOCKS={"minecraft:air":0,"minecraft:cave_air":0,"minecraft:void_air":0,"minecraft:stone":1,"minecraft:glowstone":2}
BASE="schema_version origin dimensions order palette states properties_preserved".split()
EXTRA="data_version chunk_status is_light_on block_light sky_light".split()
MAX=2*1024*1024
def reject_constant(_):raise Invalid("nonfinite")
def load(path):
    with path.open("rb") as f:raw=f.read(MAX+1)
    check(0<len(raw)<=MAX,"input bound")
    return json.loads(raw,object_pairs_hook=no_dups,parse_constant=reject_constant),hashlib.sha256(raw).hexdigest()
def exact(v,keys,label):check(type(v) is dict and set(v)==set(keys),label)
def exact_ints(v,expected):
    return type(v) is list and len(v)==len(expected) and all(type(a) is int and a==b for a,b in zip(v,expected))
def integers(v,length,hi):
    return type(v) is list and len(v)==length and all(type(x) is int and 0<=x<=hi for x in v)
def nibble(light):
    exact(light,["present","encoding","packed_hex","values"],"light fields")
    check(type(light["present"]) is bool and light["encoding"]=="nibble-low-even","light encoding")
    if not light["present"]:
        check(light["packed_hex"] is None and light["values"] is None,"absent light payload")
        return None
    hx=light["packed_hex"];values=light["values"]
    check(type(hx) is str and re.fullmatch(r"[0-9a-f]{4096}",hx) is not None and integers(values,4096,15),"explicit light bytes")
    b=bytes.fromhex(hx)
    decoded=[n for v in b for n in (v&15,v>>4)]
    check(decoded==values,"packed nibble mismatch")
    return values
def section(path):
    s,digest=load(path);exact(s,BASE+EXTRA,"section schema")
    base=validate({k:s[k] for k in BASE})
    check(base["origin"]==ORIGIN and type(s["data_version"]) is int and s["data_version"]==4440 and
          s["chunk_status"]=="minecraft:full" and s["is_light_on"] is True,"chunk metadata/origin")
    # Validate explicit encoding, but never use sky values in block-light comparison.
    v=nibble(s["block_light"]);nibble(s["sky_light"])
    ids=[]
    for i in base["states"]:
        p=base["palette"][i];check(p["id"] in BLOCKS and p["properties"]=={},"unsupported target block state")
        ids.append(BLOCKS[p["id"]])
    return ids,v,digest
def prediction(binary):
    p=subprocess.run([str(binary.resolve(strict=True))],capture_output=True,text=True,encoding="utf-8",timeout=15)
    check(p.returncode==0 and len(p.stdout.encode("utf-8"))<=MAX,"native predictor failure")
    r=json.loads(p.stdout,object_pairs_hook=no_dups,parse_constant=reject_constant)
    exact(r,["schema_version","scope","phases"],"native root")
    check(type(r["schema_version"]) is int and r["schema_version"]==1 and r["scope"]=="finite_opaque_air_glowstone_block_light_only","native schema")
    ps=r["phases"];check(type(ps) is list and len(ps)==len(PHASES),"native phases")
    out={}
    for name,v in zip(PHASES,ps):
        exact(v,["phase","block_ids","values"],"native phase")
        check(v["phase"]==name and integers(v["block_ids"],4096,2) and integers(v["values"],4096,15),"native payload")
        out[name]=v
    return out
def compare_phase(expected,path):
    ids,values,digest=section(path)
    b=sum(a!=e for a,e in zip(ids,expected["block_ids"]))
    # Missing emitting light is not an acceptable reference. A missing
    # zero-layer is still not a measured zero, so report partial only.
    check(values is not None or not any(expected["values"]),"missing emitting block-light array")
    mismatch=None if values is None else sum(a!=e for a,e in zip(values,expected["values"]))
    return {"block_cells_compared":4096,"block_id_mismatches":b,"block_light_present":values is not None,
            "explicit_block_light_cells_compared":0 if values is None else 4096,
            "block_light_mismatches":mismatch,
            "model_nonzero_cells":sum(v!=0 for v in expected["values"]),
            "observed_nonzero_cells":None if values is None else sum(v!=0 for v in values),
            "snapshot_sha256":digest}
def verify_report(path,reports):
    report,_=load(path)
    check(type(report) is dict and report.get("status")=="pass" and report.get("fixture")=="block-light" and
          report.get("scope")=="dedicated_server_no_players_no_rendering","official aggregate scope")
    jar=report.get("jar");check(type(jar) is dict and jar.get("version")=="1.21.8" and
          jar.get("sha1")=="6bce4ef400e4efaa63a13d5e6f6b500be969ef81" and type(jar.get("size_bytes")) is int and
          jar["size_bytes"]==57555044,"official jar pin")
    runs=report.get("runs");check(type(runs) is list and len(runs)==len(PHASES),"official phase count")
    nonair=[1,82,81,81]
    for phase,run,cmp,blocks in zip(PHASES,runs,reports,nonair):
        check(type(run) is dict and run.get("phase")==phase and run.get("reported_server_version")=="1.21.8" and
              run.get("ready") is True and run.get("blocks_verified") is True and
              type(run.get("exit_code")) is int and run["exit_code"]==0,"official closed phase")
        stage=run.get("block_light_phase")
        check(type(stage) is dict and stage.get("phase")==phase and stage.get("blocks_verified") is True and
              stage.get("save_flush") is True,"official phase save")
        v=stage.get("saved_light")
        check(type(v) is dict and v.get("phase")==phase and v.get("sha256")==cmp["snapshot_sha256"]
              and v.get("snapshot_file")==f"block-light-private-{phase}-x0-y192-z0.json","snapshot provenance")
        check(exact_ints(v.get("origin"),ORIGIN) and exact_ints(v.get("target_dimensions"),[16,16,16]) and
              exact_ints(v.get("margin_origin"),[-16,176,-16]) and exact_ints(v.get("margin_dimensions"),[48,48,48]) and
              type(v.get("margin_block_cells_verified")) is int and v["margin_block_cells_verified"]==110592 and
              type(v.get("non_air_blocks_in_margin")) is int and v["non_air_blocks_in_margin"]==blocks,"audited margin")
        check(type(v.get("data_version")) is int and v["data_version"]==4440 and v.get("chunk_status")=="minecraft:full" and
              v.get("is_light_on") is True and v.get("sky_light_compared") is False,"official chunk metadata")
        check(v.get("block_light_present") is cmp["block_light_present"] and type(v.get("explicit_cells_verified")) is int and
              v["explicit_cells_verified"]==cmp["explicit_block_light_cells_compared"],"official explicit count")
        if cmp["block_light_present"]:
            check(v.get("comparison")=="explicit_nibbles_exact" and type(v.get("measured_nonzero_cells")) is int and
                  v["measured_nonzero_cells"]==cmp["observed_nonzero_cells"],"official measured light")
    return sum(v["block_light_phase"]["saved_light"]["margin_block_cells_verified"] for v in runs)

def execute(binary,snapshot_dir,report_path=None):
    pred=prediction(binary);reports=[]
    for phase in PHASES:
        file=snapshot_dir/f"block-light-private-{phase}-x0-y192-z0.json"
        r=compare_phase(pred[phase],file);reports.append({"phase":phase,**r})
    mismatches=sum(x["block_id_mismatches"]+(x["block_light_mismatches"] or 0) for x in reports)
    explicit=sum(x["explicit_block_light_cells_compared"] for x in reports)
    audited=verify_report(report_path,reports) if report_path is not None else None
    return {"schema_version":1,"scope":"controlled_target_section_block_light_only",
            "status":"rejected" if mismatches else ("pass" if explicit==4096*len(PHASES) else "partial_explicit_only"),
            "phases":reports,"block_id_cells_compared":4096*len(PHASES),"explicit_block_light_cells_compared":explicit,
            "mismatches":mismatches,"absent_block_light_phases":[x["phase"] for x in reports if not x["block_light_present"]],
            "sky_light_compared":False,"provenance_scope":"official aggregate cross-checked with exact snapshot hashes and margin audit" if audited is not None else "provided snapshots only; official run and margin not cross-checked",
            "margin_block_cells_cross_checked":audited}
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--model-bin",required=True,type=pathlib.Path)
    p.add_argument("--snapshots",required=True,type=pathlib.Path)
    p.add_argument("--report",type=pathlib.Path,help="private official run aggregate for exact SHA/margin cross-check")
    a=p.parse_args()
    try:r=execute(a.model_bin,a.snapshots,a.report)
    except (Invalid,ValueError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","scope":"controlled_target_section_block_light_only","reason":"invalid_fixture_or_model_protocol"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True))
    return 0 if r["status"]=="pass" else 2 if r["status"]=="partial_explicit_only" else 1
if __name__=="__main__":raise SystemExit(main())
