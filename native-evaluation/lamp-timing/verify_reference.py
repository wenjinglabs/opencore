#!/usr/bin/env python3
"""Compare actual frozen Java server observations to original Rust lamp model."""
import argparse
import hashlib
import json
import pathlib
import subprocess
import sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"mc-headless"/"rust-adapter"))
from adapter import validate, Invalid, check, no_dups
SRC=[8,200,8];LAMP=[9,200,8];ORIGIN=[0,192,0]
def invalid_constant(_):raise Invalid("nonfinite JSON")
def load(path):
    with path.open("rb") as f:raw=f.read(2*1024*1024+1)
    check(0<len(raw)<=2*1024*1024,"input length")
    return json.loads(raw,object_pairs_hook=no_dups,parse_constant=invalid_constant),hashlib.sha256(raw).hexdigest()
def exact(o,keys,label):check(type(o) is dict and set(o)==set(keys.split()),label)
def integer(v,n):return type(v) is int and v==n
def ints(v,e):return type(v) is list and len(v)==len(e) and all(integer(a,b) for a,b in zip(v,e))
def command(c,t,on):
    exact(c,"source_on game_time after_game_time response","command fields")
    check(c["source_on"] is on and integer(c["game_time"],t) and integer(c["after_game_time"],t)
          and c["response"]=="Changed the block at 8, 200, 8","frozen source mutation")
def sample(s,t,on,token,offset=None,stepped=False):
    fields="token game_time game_time_before game_time_after source_on source_predicate_verified lamp_lit predicate_count"
    if offset is not None:fields+=" offset_ticks"
    if stepped:fields+=" step"
    exact(s,fields,"sample fields")
    check(s["token"]==token and all(integer(s[k],t) for k in ("game_time","game_time_before","game_time_after")) and
          s["source_on"] is on and s["source_predicate_verified"] is True and type(s["lamp_lit"]) is bool and
          integer(s["predicate_count"],1),"frozen predicate bracket")
    if offset is not None:check(integer(s["offset_ticks"],offset),"sample offset")
    if stepped:
        st=s["step"];exact(st,"request response before_game_time after_game_time stable_game_time","step fields")
        check(st["request"]=="tick step 1t" and st["response"]=="Stepping 1 tick(s)" and integer(st["before_game_time"],t-1) and
              integer(st["after_game_time"],t) and integer(st["stable_game_time"],t),"single tick/refreeze")
    return {"game_time":t,"source_on":on,"lamp_lit":s["lamp_lit"]}
def trace(t):
    exact(t,"freeze initial removal_command removal_samples first_unlit_offset restore_command restoration_samples first_restored_lit_offset repower_before_due_trial unfreeze_response setup post_unfreeze_settle","timeline fields")
    freeze=t["freeze"];exact(freeze,"response stable_game_time","freeze")
    start=freeze["stable_game_time"];check(type(start) is int and 0<=start<=2**64-13 and freeze["response"]=="The game is frozen","frozen game time")
    obs=[];actions=[]
    def append(s,act,when,on,token,offset=None,step=False):
        obs.append(sample(s,when,on,token,offset,step));actions.append(act)
    append(t["initial"],"observe",start,True,"MCHEADLESS_LAMP_INITIAL")
    check(obs[-1]["lamp_lit"] is True,"initial lamp")
    command(t["removal_command"],start,False);rr=t["removal_samples"]
    check(type(rr) is list and len(rr)==7,"removal coverage")
    for i,s in enumerate(rr):
        append(s,"source_off" if i==0 else "step",start+i,False,f"MCHEADLESS_LAMP_REMOVE_{i}",i,i>0)
    first=next((i for i,s in enumerate(rr) if not s["lamp_lit"]),None)
    check(first==4 and integer(t["first_unlit_offset"],4),"observed first unlit offset")
    base=start+6;command(t["restore_command"],base,True);ss=t["restoration_samples"]
    check(type(ss) is list and len(ss)==1 and integer(t["first_restored_lit_offset"],0),"restoration coverage")
    append(ss[0],"source_on",base,True,"MCHEADLESS_LAMP_RESTORE_0",0)
    check(obs[-1]["lamp_lit"] is True,"restored state")
    trial=t["repower_before_due_trial"];exact(trial,"removal_command restoration_command repower_offset_ticks observed_lit_after_repower samples","repower trial")
    check(integer(trial["repower_offset_ticks"],1) and trial["observed_lit_after_repower"] is True,"repower coverage")
    command(trial["removal_command"],base,False);command(trial["restoration_command"],base+1,True)
    ts=trial["samples"];check(type(ts) is list and len(ts)==8,"repower samples")
    append(ts[0],"source_off",base,False,"MCHEADLESS_LAMP_CANCEL_REMOVE_0",0)
    append(ts[1],"step",base+1,False,"MCHEADLESS_LAMP_CANCEL_REMOVE_1",1,True)
    append(ts[2],"source_on",base+1,True,"MCHEADLESS_LAMP_CANCEL_RESTORE_1",1)
    for i in range(2,7):
        append(ts[i+1],"step",base+i,True,f"MCHEADLESS_LAMP_CANCEL_POWERED_{i}",i,True)
    check(t["unfreeze_response"]=="The game is running normally" and obs[-1]["lamp_lit"] is True,"final unfreeze state")
    check(len(obs)==17,"trace coverage")
    return start,actions,obs
def model(binary,start,actions):
    request=f"LAMP1\t{start}\n"+"\n".join(actions)+"\n"
    p=subprocess.run([str(binary.resolve(strict=True))],input=request,capture_output=True,text=True,encoding="utf-8",timeout=10)
    check(p.returncode==0 and len(p.stdout.encode("utf-8"))<=65536,"native trace failure")
    r=json.loads(p.stdout,object_pairs_hook=no_dups,parse_constant=invalid_constant)
    exact(r,"schema_version scope queue_parity observations","native trace")
    check(integer(r["schema_version"],1) and r["scope"]=="direct_lamp_validated_subset" and r["queue_parity"] is True,"queue parity")
    out=r["observations"];check(type(out) is list and len(out)==len(actions),"native trace count")
    for o in out:
        exact(o,"game_time source_on lamp_lit","native observation")
        check(type(o["game_time"]) is int and type(o["source_on"]) is bool and type(o["lamp_lit"]) is bool,"native observation types")
    return out
def saved(run,snapshots,phase):
    check(run.get("phase")==phase and run.get("reported_server_version")=="1.21.8" and run.get("ready") is True and
          run.get("save_flush") is True and integer(run.get("exit_code"),0),"official clean stop")
    if phase=="restart":check(run.get("restart_predicate_verified") is True,"restart predicate")
    q=run.get("saved_state")
    exact(q,"phase sha256 snapshot_file target_cells_verified margin_block_cells_verified non_air source_on lamp_lit","saved aggregate")
    name=f"lamp-timing-private-{phase}-x0-y192-z0.json"
    check(q["phase"]==phase and q["snapshot_file"]==name and integer(q["target_cells_verified"],4096) and
          integer(q["margin_block_cells_verified"],110592) and integer(q["non_air"],2) and
          q["source_on"] is True and q["lamp_lit"] is True,"saved margin and final state")
    s,digest=load(snapshots/name);check(digest==q["sha256"],"snapshot digest");s=validate(s);check(s["origin"]==ORIGIN,"section origin")
    mismatch=0
    for i,k in enumerate(s["states"]):
        pos=[i%16,192+i//256,(i//16)%16]
        expected={"id":"minecraft:air","properties":{}}
        if pos==SRC:expected={"id":"minecraft:redstone_block","properties":{}}
        if pos==LAMP:expected={"id":"minecraft:redstone_lamp","properties":{"lit":"true"}}
        mismatch+=s["palette"][k]!=expected
    check(mismatch==0,"saved actual block mismatch")
    return 4096
def execute(binary,report,snapshots):
    r,_=load(report)
    check(type(r) is dict and integer(r.get("schema_version"),1) and r.get("fixture")=="direct-lamp-temporal" and
          r.get("scope")=="dedicated_server_no_players_no_rendering" and r.get("status")=="pass","official report scope")
    jar=r.get("jar");check(type(jar) is dict and jar.get("version")=="1.21.8" and
          jar.get("sha1")=="6bce4ef400e4efaa63a13d5e6f6b500be969ef81" and integer(jar.get("size_bytes"),57555044),"official jar pin")
    geo=r.get("geometry");exact(geo,"lamp margin_dimensions margin_origin origin scope source","geometry")
    check(ints(geo["lamp"],LAMP) and ints(geo["source"],SRC) and ints(geo["origin"],ORIGIN) and
          ints(geo["margin_dimensions"],[48,48,48]) and ints(geo["margin_origin"],[-16,176,-16]) and
          geo["scope"]=="direct adjacent power, single isolated lamp","geometry scope")
    runs=r.get("runs");check(type(runs) is list and len(runs)==2 and all(type(v) is dict for v in runs),"official runs")
    start,actions,observed=trace(runs[0].get("timeline"))
    predicted=model(binary,start,actions)
    mismatches=sum(a!=b for a,b in zip(predicted,observed))
    cells=sum(saved(run,snapshots,phase) for run,phase in zip(runs,["temporal","restart"]))
    return {"schema_version":1,"status":"rejected" if mismatches else "pass","scope":"direct_lamp_frozen_observed_transition_subset",
            "observations_compared":len(observed),"mismatches":mismatches,"first_unlit_offset":4,"restore_immediate_offset":0,
            "repower_before_due_at_offset":1,"last_repower_trial_offset_verified":6,"initial_game_time":start,"final_observed_game_time":observed[-1]["game_time"],
            "sorted_wheel_model_parity":True,"actual_saved_final_cells_compared":cells,"actual_margin_cells_cross_checked":221184,
            "pending_event_persistence_verified":False}
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--model-bin",required=True,type=pathlib.Path)
    p.add_argument("--report",required=True,type=pathlib.Path)
    p.add_argument("--snapshots",required=True,type=pathlib.Path)
    a=p.parse_args()
    try:r=execute(a.model_bin,a.report,a.snapshots)
    except (Invalid,ValueError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","scope":"direct_lamp_frozen_observed_transition_subset","reason":"invalid_actual_reference_or_native_protocol"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
