#!/usr/bin/env python3
"""Strict comparison with private complete official saved channel section."""
import argparse
import hashlib
import json
import pathlib
import re
import subprocess
import sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"mc-headless"/"rust-adapter"))
from adapter import validate, Invalid, check, no_dups
PHASES=["flowing","restart_flowing","removed","restart_removed"]
ORIGIN=[0,192,0]
MARGIN_ORIGIN=[-16,176,-16]
LENGTH=12
def scalar(n):return {"id":"minecraft:"+n,"properties":{}}
AIR=scalar("air");STONE=scalar("stone")
def reject_constant(_):raise Invalid("nonfinite JSON")
def load(path):
    with path.open("rb") as f:raw=f.read(2*1024*1024+1)
    check(0<len(raw)<=2*1024*1024,"input bound")
    return json.loads(raw,object_pairs_hook=no_dups,parse_constant=reject_constant),hashlib.sha256(raw).hexdigest()
def exact(o,keys,label):check(type(o) is dict and set(o)==set(keys.split()),label)
def ints_exact(value,expected):
    return type(value) is list and len(value)==len(expected) and all(type(a) is int and a==b for a,b in zip(value,expected))
def levels_exact(value,expected):
    return type(value) is list and len(value)==len(expected) and all(type(a) is type(b) and a==b for a,b in zip(value,expected))
def level(state):
    if state==AIR:return None
    if type(state) is not dict or set(state)!={"id","properties"} or state["id"]!="minecraft:water":return "unsupported"
    props=state["properties"]
    if type(props) is not dict or set(props)!={"level"} or type(props["level"]) is not str or re.fullmatch(r"[0-7]",props["level"]) is None:return "unsupported"
    return int(props["level"])
def prediction(binary):
    p=subprocess.run([str(binary.resolve(strict=True)),str(LENGTH)],capture_output=True,text=True,encoding="utf-8",timeout=10)
    check(p.returncode==0 and len(p.stdout.encode("utf-8"))<=65536,"native model failure")
    r=json.loads(p.stdout,object_pairs_hook=no_dups,parse_constant=reject_constant)
    exact(r,"schema_version scope channel_cells phases","native root")
    check(type(r["schema_version"]) is int and r["schema_version"]==1 and r["scope"]=="isolated_horizontal_single_source_settled_only"
          and type(r["channel_cells"]) is int and r["channel_cells"]==LENGTH,"native schema")
    ps=r["phases"];check(type(ps) is list and len(ps)==len(PHASES),"native phases")
    out={}
    for name,v in zip(PHASES,ps):
        exact(v,"phase source_present cells","native phase")
        on=name in ("flowing","restart_flowing")
        check(v["phase"]==name and v["source_present"] is on and type(v["cells"]) is list and len(v["cells"])==LENGTH,"native phase")
        parsed=[level(c) for c in v["cells"]]
        # Enforce isolated-source protocol shape, not arbitrary fluid states.
        check(levels_exact(parsed,[i if on and i<=7 else None for i in range(LENGTH)]),"native unsupported state/level")
        out[name]=v
    return out
def expected_map(pred):
    # 42 floor cells, 28 sidewall cells, 2 end caps. No other fluid or geometry.
    result={}
    def put(pos,v):
        check(pos not in result,"overlap")
        result[pos]=v
    for x in range(14):
        for z in range(7,10):put((x,200,z),STONE)
        for z in (7,9):put((x,201,z),STONE)
    for x in (0,13):put((x,201,8),STONE)
    for i,c in enumerate(pred["cells"]):put((i+1,201,8),c)
    check(len(result)==84,"controlled geometry")
    return result
def compare_phase(pred,path):
    s,digest=load(path);s=validate(s)
    check(s["origin"]==ORIGIN,"target origin")
    expected=expected_map(pred);observed=["unsupported"]*LENGTH
    counts={"checked_cells":0,"controlled_cells":0,"outside_cells":0,"state_mismatches":0,
            "channel_state_mismatches":0,"outside_channel_mismatches":0,"unexpected_outside_fluid":0,
            "unsupported_channel_states":0}
    for i,v in enumerate(s["states"]):
        p=(i%16,192+i//256,(i//16)%16);a=s["palette"][v];counts["checked_cells"]+=1
        if p in expected:counts["controlled_cells"]+=1
        else:counts["outside_cells"]+=1
        channel=p[1:]==(201,8) and 1<=p[0]<=LENGTH
        if a!=expected.get(p,AIR):
            counts["state_mismatches"]+=1
            counts["channel_state_mismatches" if channel else "outside_channel_mismatches"]+=1
        if channel:
            q=level(a);observed[p[0]-1]=q
            if q=="unsupported":counts["unsupported_channel_states"]+=1
        elif a["id"] in ("minecraft:water","minecraft:lava","minecraft:bubble_column") or a["properties"].get("waterlogged")=="true":
            counts["unexpected_outside_fluid"]+=1
    check(counts["checked_cells"]==4096 and counts["controlled_cells"]==84,"target incomplete")
    expected_levels=[level(v) for v in pred["cells"]]
    return {"phase":pred["phase"],**counts,"observed_levels":observed,"expected_levels":expected_levels,
            "source_cells":sum(type(v) is int and v==0 for v in observed),
            "flowing_cells":sum(type(v) is int and 1<=v<=7 for v in observed),
            "dry_channel_cells":sum(v is None for v in observed),"snapshot_sha256":digest}
def verify_report(path,comparisons):
    report,_=load(path)
    check(type(report) is dict and report.get("status") in ("pass","failed","rejected") and
          report.get("fixture")=="water-channel" and report.get("scope")=="dedicated_server_no_players_no_rendering","official aggregate")
    jar=report.get("jar");check(type(jar) is dict and jar.get("version")=="1.21.8" and
          jar.get("sha1")=="6bce4ef400e4efaa63a13d5e6f6b500be969ef81" and type(jar.get("size_bytes")) is int and
          jar["size_bytes"]==57555044,"official jar pin")
    runs=report.get("runs");check(type(runs) is list and len(runs)==len(PHASES),"official phase count")
    for run,c in zip(runs,comparisons):
        phase=c["phase"];check(type(run) is dict and run.get("phase")==phase and run.get("ready") is True and
              run.get("predicate_verified") is True and run.get("save_flush") is True and
              run.get("reported_server_version")=="1.21.8" and
              (phase!="removed" or run.get("preceding_flow_verified") is True) and
              type(run.get("exit_code")) is int and run["exit_code"]==0,"official closed phase")
        v=run.get("saved_water");check(type(v) is dict and v.get("phase")==phase and v.get("sha256")==c["snapshot_sha256"] and
              v.get("snapshot_file")==f"water-private-{phase}-x0-y192-z0.json","snapshot provenance")
        check(ints_exact(v.get("margin_origin"),MARGIN_ORIGIN) and ints_exact(v.get("margin_dimensions"),[48,48,48]) and
              type(v.get("margin_block_cells_verified")) is int and v["margin_block_cells_verified"]==110592 and
              type(v.get("target_cells_verified")) is int and v["target_cells_verified"]==4096 and
              ints_exact(v.get("target_origin"),ORIGIN),"audited margin")
        positions=v.get("channel_positions")
        check(type(positions) is list and len(positions)==LENGTH and all(ints_exact(q,[i+1,201,8]) for i,q in enumerate(positions)),"audited channel coordinates")
        check(v.get("comparison")=="exact","official comparison not exact")
        for k,e in [("outside_channel_stone",72),("outside_channel_fluid",0),("holes_or_other_blocks",0),
                    ("source_cells",c["source_cells"]),("flowing_cells",c["flowing_cells"]),("dry_channel_cells",c["dry_channel_cells"]),
                    ("falling_levels",0),("level_mismatches",c["channel_state_mismatches"])]:
            check(type(v.get(k)) is int and v[k]==e,"official channel audit")
        check(levels_exact(v.get("observed_levels"),c["observed_levels"]) and levels_exact(v.get("expected_levels"),c["expected_levels"]),"official level evidence")
    return 110592*len(runs),report["status"]=="pass"
def execute(binary,snapshots,report=None):
    pred=prediction(binary);rs=[]
    for phase in PHASES:rs.append(compare_phase(pred[phase],snapshots/f"water-private-{phase}-x0-y192-z0.json"))
    mismatch=sum(r["state_mismatches"] for r in rs);audit=None;official_pass=None
    if report is not None:
        try:audit,official_pass=verify_report(report,rs)
        except (Invalid,ValueError,OSError,UnicodeError,RecursionError):
            # Keep exact observed mismatch counts even when aggregate proof fails.
            official_pass=False
    return {"schema_version":1,"status":"rejected" if mismatch or official_pass is False else "pass",
            "scope":"isolated_horizontal_single_source_settled_target_states_only","phases":rs,
            "total_target_cells_checked":sum(x["checked_cells"] for x in rs),"mismatches":mismatch,
            "margin_block_cells_cross_checked":audit,"official_report_pass":official_pass,
            "provenance_scope":"provided snapshots only; official run/margin not cross-checked" if report is None else
                ("official aggregate cross-checked with snapshot hashes and margin audit" if official_pass else "official aggregate not verified; no parity claim")}
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--model-bin",required=True,type=pathlib.Path)
    p.add_argument("--snapshots",required=True,type=pathlib.Path)
    p.add_argument("--report",type=pathlib.Path)
    a=p.parse_args()
    try:r=execute(a.model_bin,a.snapshots,a.report)
    except (Invalid,ValueError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","scope":"isolated_horizontal_single_source_settled_target_states_only","reason":"invalid_fixture_or_model_protocol"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
