#!/usr/bin/env python3
"""Independent strict validation of the frozen-step lamp report and private saved targets.
Does not contact Minecraft or infer a tick duration from wall-clock timings.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re

SHA1="6bce4ef400e4efaa63a13d5e6f6b500be969ef81"
ORIGIN=[0,192,0]
SOURCE=(8,200,8);LAMP=(9,200,8)

def need(ok,msg):
    if not ok:raise ValueError(msg)
def intval(v):return type(v)is int and 0<=v<2**31
def pair_object(xs):
    d={}
    for k,v in xs:
        need(k not in d,"duplicate report field");d[k]=v
    return d

def read(path,limit=512*1024):
    with Path(path).open("rb") as f:b=f.read(limit+1)
    need(len(b)<=limit,"artifact exceeds cap")
    return json.loads(b.decode("utf-8"),object_pairs_hook=pair_object),hashlib.sha256(b).hexdigest()

def change(c,tick,on):
    need(intval(c["game_time"]) and intval(c["after_game_time"]) and c["game_time"]==c["after_game_time"]==tick and c["source_on"] is on,"source command game time/on-state differs")
    need(c["response"]=="Changed the block at 8, 200, 8","missing actual source change response")

def sample(s,tick,on,offset=None,prev=None,token=None):
    if token is not None:need(s["token"]==token,"unexpected observed marker token")
    need(all(intval(s[k]) for k in ("game_time","game_time_before","game_time_after")) and s["game_time"]==s["game_time_before"]==s["game_time_after"]==tick,"lamp sample game-time bracket differs")
    need(s["source_on"] is on and s["source_predicate_verified"] is True and type(s["lamp_lit"]) is bool and type(s["predicate_count"]) is int and s["predicate_count"]==1,"lamp predicate not exclusive/verified")
    if offset is not None:need(type(s["offset_ticks"]) is int and s["offset_ticks"]==offset,"missing/incorrect tick offset")
    else:need("offset_ticks" not in s,"unexpected initial offset")
    if prev is None:
        need("step" not in s,"sample unexpectedly steps")
    else:
        p=s["step"];need(all(intval(p[k]) for k in ("before_game_time","after_game_time","stable_game_time")) and tick==prev+1 and p["before_game_time"]==prev and p["after_game_time"]==p["stable_game_time"]==tick,"step not exactly +1/refrozen")
        need(p["request"]=="tick step 1t" and p["response"]=="Stepping 1 tick(s)","unexpected real step command/response")
    return s["lamp_lit"]

def series(rows,start,on,prefix):
    need(type(rows)is list and rows,"empty observed series")
    flags=[]
    for i,s in enumerate(rows):flags.append(sample(s,start+i,on,i,None if i==0 else start+i-1,prefix+str(i)))
    return flags,start+len(rows)-1

def validate_temporal(t):
    f=t["freeze"];start=f["stable_game_time"]
    need(intval(start) and f["response"]=="The game is frozen","missing exact real freeze response")
    need(sample(t["initial"],start,True,token="MCHEADLESS_LAMP_INITIAL"),"initial lamp unlit")
    change(t["removal_command"],start,False)
    removed,now=series(t["removal_samples"],start,False,"MCHEADLESS_LAMP_REMOVE_")
    first=next((i for i,v in enumerate(removed) if not v),None)
    need(first is not None and intval(t["first_unlit_offset"]) and t["first_unlit_offset"]==first and not any(removed[first:]) and len(removed)>=first+3,"invalid/underdetermined observed off transition")
    change(t["restore_command"],now,True)
    restore,now=series(t["restoration_samples"],now,True,"MCHEADLESS_LAMP_RESTORE_")
    first_on=next((i for i,v in enumerate(restore) if v),None)
    need(first_on is not None and intval(t["first_restored_lit_offset"]) and t["first_restored_lit_offset"]==first_on and first_on==len(restore)-1,"invalid observed restoration")
    trial=t["repower_before_due_trial"];trial_flags=None
    if first>=2:
        need(type(trial)is dict and trial["repower_offset_ticks"]==1,"missing re-power-before-due trial")
        change(trial["removal_command"],now,False)
        a=trial["samples"];need(len(a)==first+4,"incomplete trial through original due+2")
        trial_flags=[sample(a[0],now,False,0,token="MCHEADLESS_LAMP_CANCEL_REMOVE_0"),sample(a[1],now+1,False,1,now,"MCHEADLESS_LAMP_CANCEL_REMOVE_1")]
        change(trial["restoration_command"],now+1,True)
        trial_flags.append(sample(a[2],now+1,True,1,token="MCHEADLESS_LAMP_CANCEL_RESTORE_1"))
        for i,row in enumerate(a[3:],2):trial_flags.append(sample(row,now+i,True,i,now+i-1,"MCHEADLESS_LAMP_CANCEL_POWERED_"+str(i)))
        need(trial_flags[1] and all(trial_flags[2:]) and trial["observed_lit_after_repower"] is True,"actual re-power trial inconsistent")
    else:need(trial is None,"unexpected trial outside measured window")
    need(t["unfreeze_response"]=="The game is running normally","missing exact actual unfreeze response")
    return {"initial_game_time":start,"first_unlit_offset_ticks":first,"removal_lit_by_offset":removed,
            "first_restored_lit_offset_ticks":first_on,"restore_lit_by_offset":restore,
            "repower_trial_lit":trial_flags,"repower_trial_completed":trial is not None,
            "observed_frozen_samples":1+len(removed)+len(restore)+(len(trial_flags) if trial_flags else 0)}

def saved(stage,directory):
    s=stage["saved_state"];phase=stage["phase"]
    need(stage["ready"] is True and stage["reported_server_version"]=="1.21.8" and stage["save_flush"]is True and type(stage["exit_code"])is int and stage["exit_code"]==0,"boot did not prove clean 1.21.8 shutdown")
    need(s["phase"]==phase and s["target_cells_verified"]==4096 and s["margin_block_cells_verified"]==110592 and s["non_air"]==2 and s["source_on"]is True and s["lamp_lit"]is True,"saved-state evidence fields differ")
    name="lamp-timing-private-"+phase+"-x0-y192-z0.json";need(s["snapshot_file"]==name,"unexpected snapshot location")
    section,digest=read(Path(directory)/name);need(s["sha256"]==digest,"saved target SHA mismatch")
    need(section["schema_version"]==1 and section["origin"]==ORIGIN and section["dimensions"]==[16]*3 and section["order"]=="x-fastest,z-next,y-last" and section["properties_preserved"] is True,"saved target metadata differs")
    states=section["states"];pal=section["palette"];need(type(states)is list and len(states)==4096 and type(pal)is list and 1<=len(pal)<=4096,"saved target buffers")
    for i,v in enumerate(states):
        need(type(v)is int and 0<=v<len(pal),"invalid saved palette index")
        p=(i%16,192+i//256,(i//16)%16)
        want={"id":"minecraft:redstone_block","properties":{}} if p==SOURCE else {"id":"minecraft:redstone_lamp","properties":{"lit":"true"}} if p==LAMP else {"id":"minecraft:air","properties":{}}
        need(pal[v]==want,"saved target state differs")
    return 4096

def validate(r,directory):
    need(r["schema_version"]==1 and r["status"]=="pass" and r["scope"]=="dedicated_server_no_players_no_rendering" and r["fixture"]=="direct-lamp-temporal","not a successful actual temporal reference")
    need(r["jar"]["version"]=="1.21.8" and r["jar"]["sha1"]==SHA1 and r["jar"]["size_bytes"]==57555044,"incorrect pinned actual server")
    need(r["geometry"]["origin"]==ORIGIN and r["geometry"]["source"]==list(SOURCE) and r["geometry"]["lamp"]==list(LAMP) and r["geometry"]["margin_dimensions"]==[48]*3,"fixture geometry differs")
    need([s["phase"] for s in r["runs"]]==["temporal","restart"],"missing read-only restart")
    out=validate_temporal(r["runs"][0]["timeline"])
    need(r["runs"][1]["restart_predicate_verified"] is True,"restart predicate not confirmed")
    out["saved_target_cells_verified"]=sum(saved(s,directory) for s in r["runs"])
    out["runner_recorded_margin_block_cells_verified"]=sum(s["saved_state"]["margin_block_cells_verified"] for s in r["runs"])
    out["status"]="actual_reference_exact";out["scope"]="direct adjacent lamp temporal observations; no general scheduler/restart-pending claims"
    return out

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("report",type=Path);p.add_argument("--snapshots",required=True,type=Path);a=p.parse_args()
    try:
        r,_=read(a.report);out=validate(r,a.snapshots)
    except (KeyError,TypeError,IndexError,ValueError,OSError,UnicodeError,RecursionError) as e:
        print(json.dumps({"status":"failed","error":str(e)[:150]}));return 1
    print(json.dumps(out,indent=2));return 0
if __name__=="__main__":raise SystemExit(main())
