#!/usr/bin/env python3
"""Compare ORIGINAL Rust line model to PRIVATE complete saved-section fixture."""
import argparse
from collections import Counter
import json
import pathlib
import re
import subprocess
import sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"mc-headless"/"rust-adapter"))
from adapter import read_section, Invalid, check, no_dups
LINES=[(2,1),(5,4),(15,7),(16,10),(17,13)]
PHASES=["powered","off","repowered","restart"]
ORIGINS=[(0,96,0),(16,96,0)]
AIR={"minecraft:air","minecraft:cave_air","minecraft:void_air"}
def scalar(name):return {"id":"minecraft:"+name,"properties":{}}
def exact(obj, keys, label):
    check(type(obj) is dict and set(obj)==set(keys.split()),label)
def reject_constant(_):raise Invalid("nonfinite native output")
def prediction(binary):
    proc=subprocess.run([str(binary.resolve(strict=True))]+[str(n) for n,_ in LINES],capture_output=True,text=True,encoding="utf-8",timeout=10)
    check(proc.returncode==0 and len(proc.stdout.encode("utf-8"))<=128*1024,"native model failure")
    obj=json.loads(proc.stdout,object_pairs_hook=no_dups,parse_constant=reject_constant)
    exact(obj,"schema_version scope lines","native root")
    check(type(obj["schema_version"]) is int and obj["schema_version"]==1 and obj["scope"]=="isolated_flat_plus_x_settled_only","native schema")
    ls=obj["lines"];check(type(ls) is list and len(ls)==len(LINES),"native lines")
    result={}
    for line,(n,z) in zip(ls,LINES):
        exact(line,"wire_count phases","native line");check(type(line["wire_count"]) is int and line["wire_count"]==n,"wire count")
        phases=line["phases"];check(type(phases) is list and len(phases)==len(PHASES),"phase count")
        for observed,phase in zip(phases,PHASES):
            exact(observed,"phase source wires lamp","native phase");check(observed["phase"]==phase,"phase order")
            check(observed["source"]==scalar("air" if phase=="off" else "redstone_block"),"native source")
            wires=observed["wires"];check(type(wires) is list and len(wires)==n,"native wires")
            for w in wires:
                exact(w,"id properties","native wire");check(w["id"]=="minecraft:redstone_wire","native wire id")
                p=w["properties"];exact(p,"east north power south west","native wire properties")
                check(p["east"]==p["west"]=="side" and p["north"]==p["south"]=="none","unsupported shape")
                check(type(p["power"]) is str and re.fullmatch(r"[0-9]|1[0-5]",p["power"]) is not None,"wire power")
            lamp=observed["lamp"];exact(lamp,"id properties","native lamp")
            check(lamp["id"]=="minecraft:redstone_lamp" and lamp["properties"] in [{"lit":"true"},{"lit":"false"}],"lamp state")
            result[(phase,n)]=observed
    return result
def expected_cells(pred,phase):
    exact_map={}
    def put(pos,state):
        check(pos not in exact_map,"overlapping model geometry")
        x,y,z=pos;check(0<=x<32 and 96<=y<112 and 0<=z<16,"model geometry outside complete sections")
        exact_map[pos]=state
    for n,z in LINES:
        p=pred[(phase,n)]
        for x in range(1,n+3):put((x,100,z),scalar("stone"))
        put((1,101,z),p["source"])
        for i,w in enumerate(p["wires"]):put((i+2,101,z),w)
        put((n+2,101,z),p["lamp"])
    return exact_map
def verify_phase(pred,phase,sections):
    expected=expected_cells(pred,phase)
    counts=Counter();seen=set()
    check(len(sections)==len(ORIGINS),"wrong section count")
    for s in sections:
        origin=tuple(s["origin"]);check(origin in ORIGINS and origin not in seen,"missing/duplicate/unexpected section origin");seen.add(origin)
        ox,oy,oz=origin
        for i,idx in enumerate(s["states"]):
            p=(ox+i%16,oy+i//256,oz+(i//16)%16);actual=s["palette"][idx];counts["checked_cells"]+=1
            if p in expected:
                counts["line_cells"]+=1
                if actual!=expected[p]:counts["line_state_mismatches"]+=1
            else:
                counts["outside_line_cells"]+=1
                if actual["id"] not in AIR or actual["properties"]!={}:counts["outside_line_non_air_or_properties"]+=1
    check(seen==set(ORIGINS) and counts["checked_cells"]==8192 and counts["line_cells"]==len(expected),"geometry incomplete")
    counts["mismatches"]=counts["line_state_mismatches"]+counts["outside_line_non_air_or_properties"]
    return dict(sorted(counts.items()))
def execute(binary,snapshot_dir):
    pred=prediction(binary);stages=[]
    for phase in PHASES:
        sections=[read_section(snapshot_dir/f"redstone-private-{phase}-x{x}-y{y}-z{z}.json") for x,y,z in ORIGINS]
        counts=verify_phase(pred,phase,sections)
        stages.append({"phase":phase,**counts})
    mismatch=sum(s["mismatches"] for s in stages)
    r={"schema_version":1,"status":"rejected" if mismatch else "pass","scope":"isolated_flat_plus_x_settled_saved_state_only",
        "phases":stages,"wire_count_cases":[n for n,_ in LINES],"total_cells_checked":sum(s["checked_cells"] for s in stages),
        "mismatches":mismatch,"single_dust_supported":False}
    if not mismatch:
        r["verified_line_endpoints"]=[{"wire_count":n,"phases":[{"phase":p,"last_wire_power":int(pred[(p,n)]["wires"][-1]["properties"]["power"]),
                       "lamp_lit":pred[(p,n)]["lamp"]["properties"]["lit"]=="true"} for p in PHASES]} for n,_ in LINES]
    return r
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--model-bin",required=True,type=pathlib.Path)
    p.add_argument("--snapshots",required=True,type=pathlib.Path,help="private directory of 8 exact section exports, final chosen fixture only")
    a=p.parse_args()
    try:r=execute(a.model_bin,a.snapshots)
    except (Invalid,ValueError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","reason":"invalid_fixture_or_native_protocol","scope":"isolated_flat_plus_x_settled_saved_state_only"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
