#!/usr/bin/env python3
"""Compare exact private official falling-sand trajectory to original model."""
import argparse, hashlib, json, math, pathlib, re, struct, subprocess, sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"mc-headless"/"rust-adapter"))
from adapter import validate, Invalid, check, no_dups
ORIGIN=[0,192,0];FLOOR=[8,200,8];LAND=[8,201,8];SUPPORT=[8,204,8];ORIGINAL=[8,205,8]
DEC=re.compile(r"-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?")
def invalid_constant(_):raise Invalid("nonfinite JSON")
def load(path):
    with path.open("rb") as f:raw=f.read(2*1024*1024+1)
    check(0<len(raw)<=2*1024*1024,"input length")
    return json.loads(raw,object_pairs_hook=no_dups,parse_constant=invalid_constant),hashlib.sha256(raw).hexdigest()
def exact(o,keys,label):check(type(o) is dict and set(o)==set(keys.split()),label)
def integer(v,n):return type(v) is int and v==n
def ints(v,e):return type(v) is list and len(v)==len(e) and all(integer(a,b) for a,b in zip(v,e))
def finite(v):
    return type(v) in (int,float) and -1024<=v<=1024 and math.isfinite(v)
def bits(v):return struct.pack(">d",float(v))
def bit_equal(a,b):return bits(a)==bits(b)
def observed_vec(raw,vals):
    check(type(raw) is list and type(vals) is list and len(raw)==len(vals)==3,"vector shape")
    for s,v in zip(raw,vals):
        check(type(s) is str and 0<len(s)<=64 and DEC.fullmatch(s) is not None and finite(v),"decimal vector")
        f=float(s);check(finite(f) and bit_equal(f,v),"decimal/numeric mismatch")
    return [float(v) for v in vals]
def sample(s,t,token,initial=False,offset=None):
    fields="token game_time game_time_before game_time_after floor_verified support_present intermediate_air_verified original_sand landing_sand entity_count entity_count_rechecked entity"
    if offset is not None:fields+=" offset_ticks"
    if offset is not None and offset>0:fields+=" step"
    exact(s,fields,"sample schema")
    check(s["token"]==token and all(integer(s[k],t) for k in ("game_time","game_time_before","game_time_after")) and
        s["floor_verified"] is True and s["support_present"] is initial and s["intermediate_air_verified"] is True and
        type(s["original_sand"]) is bool and type(s["landing_sand"]) is bool,"frozen controls")
    count=s["entity_count"];check(type(count) is int and count in (0,1) and integer(s["entity_count_rechecked"],count) and
        int(s["original_sand"])+int(s["landing_sand"])+count==1,"single sand conservation")
    if offset is not None:check(integer(s["offset_ticks"],offset),"offset")
    if offset is not None and offset>0:
        st=s["step"];exact(st,"request response before_game_time after_game_time stable_game_time","step fields")
        check(st["request"]=="tick step 1t" and st["response"]=="Stepping 1 tick(s)" and
              integer(st["before_game_time"],t-1) and integer(st["after_game_time"],t) and integer(st["stable_game_time"],t),"single tick/refreeze")
    entity=None
    if count:
        e=s["entity"];exact(e,"block_state position_decimal motion_decimal position motion","entity schema")
        check(e["block_state"]=="minecraft:sand","entity block state")
        pos=observed_vec(e["position_decimal"],e["position"]);motion=observed_vec(e["motion_decimal"],e["motion"])
        check(bit_equal(pos[0],8.5) and bit_equal(pos[2],8.5) and 200<=pos[1]<=206 and
              bit_equal(motion[0],0.0) and bit_equal(motion[2],0.0),"unsupported trajectory")
        entity={"position":pos,"motion":motion}
    else:check(s["entity"] is None,"unexpected entity data")
    return {"game_time":t,"support_present":initial,"original_sand":s["original_sand"],"landing_sand":s["landing_sand"],"entity":entity}
def trace(t):
    exact(t,"setup freeze initial support_removal samples first_entity_offset_ticks first_landing_offset_ticks unfreeze_response post_unfreeze_settle final_predicate","timeline")
    f=t["freeze"];exact(f,"response stable_game_time","freeze")
    start=f["stable_game_time"];check(type(start) is int and 0<=start<=2**64-19 and f["response"]=="The game is frozen","freeze clock")
    initial=sample(t["initial"],start,"MCHEADLESS_FALL_INITIAL",initial=True)
    check(initial["original_sand"] and initial["entity"] is None and not initial["landing_sand"],"initial sand")
    rm=t["support_removal"];exact(rm,"game_time_before game_time_after response","support removal")
    check(integer(rm["game_time_before"],start) and integer(rm["game_time_after"],start) and rm["response"]=="Changed the block at 8, 204, 8","frozen support mutation")
    samples=t["samples"];check(type(samples) is list and len(samples)==19,"trajectory coverage")
    obs=[initial];actions=["observe"]
    for i,s in enumerate(samples):
        obs.append(sample(s,start+i,f"MCHEADLESS_FALL_STEP_{i}",offset=i));actions.append("remove_support" if i==0 else "step")
    # Validate observed topology transitions/coverage, not the airborne
    # motion itself (the Rust comparison independently checks every component).
    entity_offsets=[i for i,o in enumerate(obs[1:]) if o["entity"] is not None]
    landing_offsets=[i for i,o in enumerate(obs[1:]) if o["landing_sand"]]
    original_offsets=[i for i,o in enumerate(obs[1:]) if o["original_sand"]]
    check(original_offsets==[0,1] and entity_offsets==list(range(2,16)) and landing_offsets==[16,17,18] and
          integer(t["first_entity_offset_ticks"],2) and integer(t["first_landing_offset_ticks"],16),"observed spawn/land scope")
    check(t["unfreeze_response"]=="The game is running normally","unfreeze")
    final=t["final_predicate"];exact(final,"blocks_verified entity_count","final predicate")
    check(final["blocks_verified"] is True and integer(final["entity_count"],0),"final state")
    return start,actions,obs
def model(binary,start,actions):
    request=f"FALL1\t{start}\n"+"\n".join(actions)+"\n"
    p=subprocess.run([str(binary.resolve(strict=True))],input=request,capture_output=True,text=True,encoding="utf-8",timeout=10)
    check(p.returncode==0 and len(p.stdout.encode("utf-8"))<=65536,"native predictor")
    r=json.loads(p.stdout,object_pairs_hook=no_dups,parse_constant=invalid_constant)
    exact(r,"schema_version scope queue_parity observations","native root")
    check(integer(r["schema_version"],1) and r["scope"]=="isolated_fitted_falling_sand_column" and r["queue_parity"] is True,"native scope")
    out=r["observations"];check(type(out) is list and len(out)==len(actions),"native count")
    for o in out:
        exact(o,"game_time support_present original_sand landing_sand entity","native state")
        check(type(o["game_time"]) is int and all(type(o[k]) is bool for k in ("support_present","original_sand","landing_sand")),"native state fields")
        e=o["entity"]
        if e is not None:
            exact(e,"position motion","native entity")
            for v in (e["position"],e["motion"]):check(type(v) is list and len(v)==3 and all(finite(x) for x in v),"native vector")
        check(int(o["original_sand"])+int(o["landing_sand"])+int(e is not None)==1,"native conservation")
    return out
def compare(expected,pred):
    state_mismatch=0;bits_compared=0;bits_mismatch=0;max_abs_error=0.0
    for a,b in zip(expected,pred):
        if any(a[k]!=b[k] for k in ("game_time","support_present","original_sand","landing_sand")) or ((a["entity"] is None)!=(b["entity"] is None)):
            state_mismatch+=1
        if a["entity"] is not None and b["entity"] is not None:
            for k in ("position","motion"):
                for x,y in zip(a["entity"][k],b["entity"][k]):
                    bits_compared+=1;bits_mismatch+=not bit_equal(x,y);max_abs_error=max(max_abs_error,abs(x-y))
    return state_mismatch,bits_compared,bits_mismatch,max_abs_error
def saved(run,snapshots,phase):
    check(run.get("phase")==phase and run.get("ready") is True and run.get("save_flush") is True and
          run.get("reported_server_version")=="1.21.8" and integer(run.get("exit_code"),0),"official close")
    if phase=="restart":
        p=run.get("restart_predicate");exact(p,"blocks_verified entity_count","restart predicate")
        check(p["blocks_verified"] is True and integer(p["entity_count"],0),"restart settled")
    v=run.get("saved_state");exact(v,"phase target_cells_verified margin_block_cells_verified non_air landed_sand snapshot_file sha256","saved aggregate")
    file=f"falling-sand-private-{phase}-x0-y192-z0.json"
    check(v["phase"]==phase and integer(v["target_cells_verified"],4096) and integer(v["margin_block_cells_verified"],110592) and
          integer(v["non_air"],2) and v["landed_sand"] is True and v["snapshot_file"]==file,"saved margin")
    s,digest=load(snapshots/file);check(digest==v["sha256"],"snapshot digest");s=validate(s);check(s["origin"]==ORIGIN,"target origin")
    for i,k in enumerate(s["states"]):
        p=[i%16,192+i//256,(i//16)%16]
        e={"id":"minecraft:"+("stone" if p==FLOOR else "sand" if p==LAND else "air"),"properties":{}}
        check(s["palette"][k]==e,"final block mismatch")
    return 4096
def execute(binary,report,snapshots):
    r,_=load(report);check(type(r) is dict and integer(r.get("schema_version"),1) and r.get("fixture")=="falling-sand-temporal" and
          r.get("scope")=="dedicated_server_no_players_no_rendering" and r.get("status")=="pass","official scope")
    jar=r.get("jar");check(type(jar) is dict and jar.get("version")=="1.21.8" and jar.get("sha1")=="6bce4ef400e4efaa63a13d5e6f6b500be969ef81" and integer(jar.get("size_bytes"),57555044),"official jar pin")
    g=r.get("geometry");exact(g,"origin margin_origin margin_dimensions floor landing temporary_support original entity_scope","geometry")
    check(all(ints(g[k],v) for k,v in {"origin":ORIGIN,"margin_origin":[-16,176,-16],"margin_dimensions":[48]*3,
              "floor":FLOOR,"landing":LAND,"temporary_support":SUPPORT,"original":ORIGINAL}.items()) and
          g["entity_scope"]=="falling_block entities in controlled overworld 48^3 volume","geometry")
    runs=r.get("runs");check(type(runs) is list and len(runs)==2 and all(type(x) is dict for x in runs),"official runs")
    start,actions,observed=trace(runs[0].get("timeline"))
    predicted=model(binary,start,actions)
    sm,n,bm,maxerr=compare(observed,predicted)
    saved_cells=sum(saved(run,snapshots,phase) for run,phase in zip(runs,["temporal","restart"]))
    return {"schema_version":1,"status":"pass" if sm==bm==0 and n==84 else "rejected",
            "scope":"single_isolated_fitted_falling_sand_column_only","observations_compared":len(observed),
            "entity_samples":sum(x["entity"] is not None for x in observed),"state_mismatches":sm,"binary64_components_compared":n,
            "binary64_component_mismatches":bm,"maximum_absolute_numeric_error":maxerr,"tolerance_used":False,
            "spawn_offset_ticks":2,"landing_offset_ticks":16,"initial_game_time":start,"last_observed_game_time":observed[-1]["game_time"],
            "queue_implementations_parity":True,"saved_final_block_cells_compared":saved_cells,"margin_block_cells_cross_checked":221184,
            "native_entity_persistence_verified":False}
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--model-bin",required=True,type=pathlib.Path);p.add_argument("--report",required=True,type=pathlib.Path);p.add_argument("--snapshots",required=True,type=pathlib.Path);a=p.parse_args()
    try:r=execute(a.model_bin,a.report,a.snapshots)
    except (Invalid,ValueError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","scope":"single_isolated_fitted_falling_sand_column_only","reason":"invalid_actual_reference_or_model_protocol"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
