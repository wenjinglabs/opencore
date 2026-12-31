#!/usr/bin/env python3
"""Strict actual one-shot ordinary piston live and settled state reference."""
import argparse,hashlib,json,math,pathlib,subprocess,sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"mc-headless"/"rust-adapter"))
from adapter import validate,Invalid,check,no_dups
SCOPE="isolated_ordinary_piston_one_stone_observed_subset"
BASE="schema_version origin dimensions order palette states properties_preserved".split()
ORIGIN=[0,192,0];SOURCE=[7,201,8];ROLES={"base":[8,201,8],"front":[9,201,8],"target":[10,201,8]}
STATES={"air":{"id":"minecraft:air","properties":{}},
        "stone":{"id":"minecraft:stone","properties":{}},
        "piston_retracted":{"id":"minecraft:piston","properties":{"extended":"false","facing":"east"}},
        "piston_extended":{"id":"minecraft:piston","properties":{"extended":"true","facing":"east"}},
        "head_full":{"id":"minecraft:piston_head","properties":{"facing":"east","short":"false","type":"normal"}},
        "moving":{"id":"minecraft:moving_piston","properties":{"facing":"east","type":"normal"}}}
SETTINGS={"enable-query":"false","enable-rcon":"false","enable-status":"false","enforce-whitelist":"true",
          "online-mode":"true","server-ip":"127.0.0.1","server-port":"0","white-list":"true"}
PREFIX="MCHEADLESS_PISTON_"
def invalid_constant(_):raise Invalid("nonfinite")
def load(path):
    with path.open("rb") as f:raw=f.read(2*1024*1024+1)
    check(0<len(raw)<=2*1024*1024,"file length")
    return json.loads(raw,object_pairs_hook=no_dups,parse_constant=invalid_constant),hashlib.sha256(raw).hexdigest()
def exact(v,keys,label):check(type(v) is dict and set(v)==set(keys.split()),label)
def integer(v,n):return type(v) is int and v==n
def ints(v,e):return type(v) is list and len(v)==len(e) and all(integer(a,b) for a,b in zip(v,e))
def bounded(v,lo,hi):return type(v) is int and lo<=v<=hi
def moving_data(d,pos):
    exact(d,"id position facing facing_tag extending source boolean_tag progress_decimal progress_tag progress moved_state","moving BE typed fields")
    check(d["id"]=="minecraft:piston" and ints(d["position"],pos) and integer(d["facing"],5) and d["facing_tag"]=="byte" and
          type(d["extending"]) is bool and type(d["source"]) is bool and d["boolean_tag"]=="byte" and d["progress_tag"]=="float","moving BE identity/byte flags")
    progress=d["progress"]
    check(type(progress) is float and progress in (0.0,0.5) and math.copysign(1.0,progress)>0 and
          d["progress_decimal"]==str(progress),"exact observed float")
    block=d["moved_state"]
    check(type(block) is dict and block in [STATES[k] for k in ("piston_retracted","stone","head_full")],"exact moved state")
    return d
def positions(v,actual):
    exact(v,"base front target","position roles");out={}
    for role,pos in ROLES.items():
        d=v[role];exact(d,"position state moving_be","position fields")
        check(ints(d["position"],pos) and type(d["state"]) is str and d["state"] in STATES,"typed position/state")
        m=d["moving_be"]
        if d["state"]=="moving":
            if actual:
                exact(m,"status contents_rechecked data","moving BE evidence")
                check(m["status"]=="typed_verified" and m["contents_rechecked"] is True,"verified frozen BE")
                m=m["data"]
            m=moving_data(m,pos)
        else:check(m is None,"nonmoving BE absent")
        out[role]={"position":pos,"state":d["state"],"moving_be":m}
    # Exactly one actual stone, including any moving payload; no
    # silently discarded/regenerated blocks.
    count=sum(x["state"]=="stone" or (x["moving_be"] is not None and x["moving_be"]["moved_state"]==STATES["stone"]) for x in out.values())
    check(count==1,"stone conservation")
    return out
def codes(s):return tuple(s["positions"][k]["state"] for k in ROLES)
def sample(s,t,token,on,offset=None,phase_offset=None):
    fields="token game_time game_time_before game_time_after source_on source_predicate_verified positions"
    if offset is not None:fields+=" offset_ticks phase_offset_ticks"
    if phase_offset is not None and phase_offset>0:fields+=" step"
    exact(s,fields,"sample schema")
    check(s["token"]==PREFIX+token and all(integer(s[k],t) for k in ("game_time","game_time_before","game_time_after")) and
          s["source_on"] is on and s["source_predicate_verified"] is True,"frozen bracket/source")
    if offset is not None:check(integer(s["offset_ticks"],offset) and integer(s["phase_offset_ticks"],phase_offset),"phase/global offset")
    if phase_offset is not None and phase_offset>0:
        st=s["step"];exact(st,"request response before_game_time after_game_time stable_game_time","step schema")
        check(st["request"]=="tick step 1t" and st["response"]=="Stepping 1 tick(s)" and integer(st["before_game_time"],t-1) and
              integer(st["after_game_time"],t) and integer(st["stable_game_time"],t),"one tick/refreeze")
    return {"game_time":t,"source_on":on,"positions":positions(s["positions"],True)}
def freeze(s):
    exact(s,"response stable_game_time","freeze")
    check(s["response"]=="The game is frozen" and bounded(s["stable_game_time"],0,2**63-1),"freeze evidence")
    return s["stable_game_time"]
def settle(s,n):
    exact(s,"requested_ticks reported_tps reported_mspt wall_ms","settle metadata")
    check(integer(s["requested_ticks"],n) and all(type(s[k]) in (int,float) and 0<s[k]<1e9 and math.isfinite(s[k]) for k in ("reported_tps","reported_mspt","wall_ms")),"settle request")
def toggle(s,t,on):
    exact(s,"source_on game_time_before game_time_after response","source transition")
    check(s["source_on"] is on and s["response"]=="Changed the block at 7, 201, 8" and integer(s["game_time_before"],t) and integer(s["game_time_after"],t),"frozen source transition")
def settled(s):
    check(codes(s)==("piston_retracted","air","stone") and s["source_on"] is False,"settled nonsticky result")
    return s["positions"]
def trace(t):
    exact(t,"setup freeze initial power_on extension_samples first_extended_settled_phase_offset_ticks extension_moving_phase_offsets_ticks power_off retraction_samples first_retracted_settled_phase_offset_ticks retraction_moving_phase_offsets_ticks moving_be_samples moving_be_typed_verified_samples moving_be_complete unfreeze_response post_unfreeze_settle final_freeze final","timeline schema")
    setup=t["setup"];exact(setup,"preload settle clear_changed_blocks_per_slab","setup")
    clear=setup["clear_changed_blocks_per_slab"];check(type(clear) is list and len(clear)==6 and all(bounded(x,0,18432) for x in clear),"controlled clear")
    settle(setup["preload"],40);settle(setup["settle"],40)
    start=freeze(t["freeze"]);check(start<=2**63-4097,"bounded start")
    initial=sample(t["initial"],start,"INITIAL",False);check(codes(initial)==("piston_retracted","stone","air"),"initial state")
    toggle(t["power_on"],start,True);toggle(t["power_off"],start+5,False)
    obs=[initial];actions=["observe"];be_count=0
    for key,name,base,on,act,expected in [
        ("extension_samples","EXTEND",0,True,"power_on",[("piston_retracted","stone","air")]+[("piston_extended","moving","moving")]*2+[("piston_extended","head_full","stone")]*3),
        ("retraction_samples","RETRACT",5,False,"power_off",[("piston_extended","head_full","stone")]+[("moving","air","stone")]*2+[("piston_retracted","air","stone")]*3)
    ]:
        ss=t[key];check(type(ss) is list and len(ss)==6,"sample coverage")
        moving_offsets=[];first=None
        for i,s in enumerate(ss):
            row=sample(s,start+base+i,f"{name}_{i}",on,offset=base+i,phase_offset=i)
            obs.append(row);actions.append(act if i==0 else "step\t1")
            check(codes(row)==expected[i],"observed block tuple")
            if "moving" in codes(row):moving_offsets.append(i)
            if codes(row)==expected[-1] and first is None:first=i
            be_count+=sum(x["moving_be"] is not None for x in row["positions"].values())
        prefix="extension" if on else "retraction";settled_name="first_extended_settled_phase_offset_ticks" if on else "first_retracted_settled_phase_offset_ticks"
        check(moving_offsets==[1,2] and ints(t[prefix+"_moving_phase_offsets_ticks"],moving_offsets) and first==3 and integer(t[settled_name],3),"moving/settled offsets")
    check(be_count==6 and integer(t["moving_be_samples"],6) and integer(t["moving_be_typed_verified_samples"],6) and t["moving_be_complete"] is True,"all six typed BE observations")
    check(t["unfreeze_response"]=="The game is running normally","unfreeze")
    settle(t["post_unfreeze_settle"],20);ft=freeze(t["final_freeze"]);dt=ft-(start+10);check(20<=dt<=4096,"bounded settle time")
    final=sample(t["final"],ft,"FINAL",False);settled(final)
    return start,actions+[f"step\t{dt}"],obs+[final]
def model(binary,start,actions):
    p=subprocess.run([str(binary.resolve(strict=True))],input=f"PIS1\t{start}\n"+"\n".join(actions)+"\n",capture_output=True,text=True,encoding="utf-8",timeout=10)
    check(p.returncode==0 and len(p.stdout.encode("utf-8"))<=65536,"native predictor")
    r=json.loads(p.stdout,object_pairs_hook=no_dups,parse_constant=invalid_constant)
    exact(r,"schema_version scope observations","native root")
    check(integer(r["schema_version"],1) and r["scope"]==SCOPE,"native scope")
    out=r["observations"];check(type(out) is list and len(out)==len(actions),"native count")
    for o in out:
        exact(o,"game_time source_on positions","native observation")
        check(bounded(o["game_time"],0,2**64-1) and type(o["source_on"]) is bool,"native clock/source")
        positions(o["positions"],False)
    return out
def saved(run,dir,phase,final):
    check(run.get("phase")==phase and run.get("reported_server_version")=="1.21.8" and run.get("ready") is True and run.get("save_flush") is True and
          integer(run.get("exit_code"),0),"official clean stop")
    if phase=="restart":
        settle(run.get("settle"),20);rt=freeze(run.get("freeze"))
        check(rt>=final["game_time"]+20,"restart clock")
        rest=sample(run.get("restart"),rt,"RESTART",False);check(settled(rest)==settled(final),"restart stable state")
    v=run.get("saved_state");exact(v,"phase target_cells_verified margin_block_cells_verified non_air margin_block_entities_verified_empty snapshot_file sha256","saved aggregate")
    name=f"piston-private-{phase}-x0-y192-z0.json"
    check(v["phase"]==phase and v["snapshot_file"]==name and v["margin_block_entities_verified_empty"] is True and all(integer(v[k],n) for k,n in [
          ("target_cells_verified",4096),("margin_block_cells_verified",110592),("non_air",2)]),"saved audit counts")
    s,digest=load(dir/name);check(digest==v["sha256"],"snapshot digest");check(type(s) is dict and set(s)==set(BASE+["block_entities"]),"saved section fields")
    base=validate({k:s[k] for k in BASE});check(ints(base["origin"],ORIGIN),"origin")
    for i,j in enumerate(base["states"]):
        p=[i%16,192+i//256,(i//16)%16];e=STATES["air"]
        if p==ROLES["base"]:e=STATES["piston_retracted"]
        if p==ROLES["target"]:e=STATES["stone"]
        check(base["palette"][j]==e,"saved block state")
    check(type(s["block_entities"]) is list and s["block_entities"]==[],"no resting block entities")
    return 4096
def execute(binary,report,snapshots):
    r,_=load(report);check(type(r) is dict and integer(r.get("schema_version"),1) and r.get("fixture")=="ordinary-piston-temporal" and
          r.get("scope")=="dedicated_server_no_players_no_rendering" and r.get("moving_be_complete") is True and r.get("status")=="pass","official report")
    jar=r.get("jar");check(type(jar) is dict and jar.get("version")=="1.21.8" and jar.get("sha1")=="6bce4ef400e4efaa63a13d5e6f6b500be969ef81" and
          jar.get("sha256")=="2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7" and integer(jar.get("size_bytes"),57555044),"official pin")
    check(r.get("settings")==SETTINGS,"loopback online-mode fixture settings")
    geo=r.get("geometry");exact(geo,"origin margin_origin margin_dimensions base front target power_source piston_facing piston_type pushed_block power_block","geometry")
    check(ints(geo["origin"],ORIGIN) and ints(geo["margin_origin"],[-16,176,-16]) and ints(geo["margin_dimensions"],[48]*3) and
          all(ints(geo[k],v) for k,v in ROLES.items()) and ints(geo["power_source"],SOURCE) and geo["piston_facing"]=="east" and geo["piston_type"]=="ordinary" and
          geo["pushed_block"]=="minecraft:stone" and geo["power_block"]=="minecraft:redstone_block","fixture geometry")
    runs=r.get("runs");check(type(runs) is list and len(runs)==2 and all(type(x) is dict for x in runs),"official runs")
    start,actions,obs=trace(runs[0].get("timeline"));predicted=model(binary,start,actions);mismatch=sum(a!=b for a,b in zip(obs,predicted))
    cells=sum(saved(x,snapshots,phase,obs[-1]) for x,phase in zip(runs,["temporal","restart"]))
    return {"schema_version":1,"status":"pass" if mismatch==0 else "rejected","scope":SCOPE,"temporal_observations_compared":len(obs),
            "state_mismatches":mismatch,"moving_be_samples_compared":6,"initial_game_time":start,"last_frozen_game_time":obs[-1]["game_time"],
            "extension_moving_offsets_ticks":[1,2],"retraction_moving_offsets_ticks":[1,2],"extension_settled_offset_ticks":3,"retraction_settled_offset_ticks":3,
            "actual_restart_settled_state_verified":True,"actual_final_block_cells_compared":cells,"margin_block_cells_cross_checked":221184,
            "actual_resting_margin_block_entities_verified_empty":True,"native_pending_motion_persistence_verified":False}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--model-bin",required=True,type=pathlib.Path)
    p.add_argument("--report",required=True,type=pathlib.Path);p.add_argument("--snapshots",required=True,type=pathlib.Path);a=p.parse_args()
    try:r=execute(a.model_bin,a.report,a.snapshots)
    except (Invalid,ValueError,KeyError,TypeError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","scope":SCOPE,"reason":"invalid_actual_reference_or_native_protocol"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
