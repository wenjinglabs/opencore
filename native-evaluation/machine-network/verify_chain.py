#!/usr/bin/env python3
"""Actual two-hopper live trace vs native; separately audit stored cooldowns."""
import argparse,hashlib,json,math,pathlib,subprocess,sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"mc-headless"/"rust-adapter"))
from adapter import validate,Invalid,check,no_dups
SCOPE="isolated_two_hopper_chain_observed_subset"
BASE="schema_version origin dimensions order palette states properties_preserved".split()
ORIGIN=[0,192,0];A=[8,201,8];B=[9,201,8];C=[10,201,8];FLOORS=[[x,200,8] for x in (8,9,10)]
HP={"enabled":"true","facing":"east"};CP={"facing":"north","type":"single","waterlogged":"false"}
A_OUT=[1,9,17,25];C_IN=[8,16,24,32];CONTENT="a_count b_count chest_count a_items b_items chest_items a_cooldown b_cooldown"
SETTINGS={"enable-query":"false","enable-rcon":"false","enable-status":"false","enforce-whitelist":"true",
          "online-mode":"true","server-ip":"127.0.0.1","server-port":"0","white-list":"true"}
def invalid_constant(_):raise Invalid("nonfinite")
def load(path):
    with path.open("rb") as f:raw=f.read(2*1024*1024+1)
    check(0<len(raw)<=2*1024*1024,"file length")
    return json.loads(raw,object_pairs_hook=no_dups,parse_constant=invalid_constant),hashlib.sha256(raw).hexdigest()
def exact(v,keys,label):check(type(v) is dict and set(v)==set(keys.split()),label)
def integer(v,n):return type(v) is int and v==n
def ints(v,e):return type(v) is list and len(v)==len(e) and all(integer(a,b) for a,b in zip(v,e))
def bounded(v,lo,hi):return type(v) is int and lo<=v<=hi
def items(v,n):
    check(bounded(n,0,4) and type(v) is list,"stack count/list")
    if n==0:check(v==[],"empty inventory");return []
    check(len(v)==1,"single observed stack")
    x=v[0];exact(x,"slot id count","stack fields")
    check(integer(x["slot"],0) and x["id"]=="minecraft:stone" and integer(x["count"],n),"typed observed stack")
    return [{"slot":0,"id":"minecraft:stone","count":n}]
def content(s,initial=False):
    n=0
    for k in ("a","b","chest"):
        c=s[k+"_count"];items(s[k+"_items"],c);n+=c
    check(n==(0 if initial else 4) and all(bounded(s[k],0,8) for k in ("a_cooldown","b_cooldown")),"conservation/cooldowns")
    return {k:s[k] for k in CONTENT.split()}
def sample(s,t,token,initial=False,offset=None):
    fields="game_time game_time_before game_time_after token contents_rechecked controls_verified "+CONTENT
    if offset is not None:fields+=" offset_ticks observed_a_out observed_chest_in"
    if offset is not None and offset>0:fields+=" step"
    exact(s,fields,"sample schema")
    check(s["token"]==token and all(integer(s[k],t) for k in ("game_time","game_time_before","game_time_after")) and
          s["contents_rechecked"] is True and s["controls_verified"] is True,"frozen bracket/controls")
    if offset is not None:check(integer(s["offset_ticks"],offset) and all(bounded(s[k],0,1) for k in ("observed_a_out","observed_chest_in")),"offset/edges")
    if offset is not None and offset>0:
        st=s["step"];exact(st,"request response before_game_time after_game_time stable_game_time","step schema")
        check(st["request"]=="tick step 1t" and st["response"]=="Stepping 1 tick(s)" and integer(st["before_game_time"],t-1) and
              integer(st["after_game_time"],t) and integer(st["stable_game_time"],t),"one tick/refreeze")
    return {"game_time":t,**content(s,initial=initial)}
def freeze(s):
    exact(s,"response stable_game_time","freeze")
    check(s["response"]=="The game is frozen" and bounded(s["stable_game_time"],0,2**63-1),"freeze evidence")
    return s["stable_game_time"]
def settle(s,n):
    exact(s,"requested_ticks reported_tps reported_mspt wall_ms","settle metadata")
    check(integer(s["requested_ticks"],n) and all(type(s[k]) in (int,float) and 0<s[k]<1e9 and math.isfinite(s[k]) for k in ("reported_tps","reported_mspt","wall_ms")),"settle request")
def settled(s):
    v=content(s)
    check(v["a_count"]==v["b_count"]==0 and v["chest_count"]==4 and v["a_cooldown"]==v["b_cooldown"]==0,"settled live state")
    return v
def trace(t):
    exact(t,"setup freeze initial insertion samples observed_a_out_offsets_ticks observed_chest_in_offsets_ticks coincident_edge_offsets_ticks first_a_empty_offset_ticks first_drained_offset_ticks unfreeze_response post_unfreeze_settle final_freeze final","timeline schema")
    setup=t["setup"];exact(setup,"preload settle clear_changed_blocks_per_slab container_placement_order","setup")
    clear=setup["clear_changed_blocks_per_slab"];check(type(clear) is list and len(clear)==6 and all(bounded(x,0,18432) for x in clear) and setup["container_placement_order"]==["chest","a","b"],"controlled geometry/placement")
    settle(setup["preload"],40);settle(setup["settle"],40)
    start=freeze(t["freeze"]);check(start<=2**63-4097,"bounded start")
    initial=sample(t["initial"],start,"MCHEADLESS_CHAIN_INITIAL",True)
    check(initial["a_cooldown"]==initial["b_cooldown"]==0,"initial cooldown")
    ins=t["insertion"];exact(ins,"request ordered_barrier_verified game_time_before game_time_after","insertion")
    check(ins["request"]=="item replace block 8 201 8 container.0 with minecraft:stone 4" and ins["ordered_barrier_verified"] is True and
          integer(ins["game_time_before"],start) and integer(ins["game_time_after"],start),"frozen insertion")
    ss=t["samples"];check(type(ss) is list and len(ss)==35,"exact sample coverage")
    obs=[initial];actions=["observe"];last_a,last_b,last_c=4,0,0;ao=[];ci=[];both=[];empty=None;drained=None
    for i,s in enumerate(ss):
        row=sample(s,start+i,f"MCHEADLESS_CHAIN_STEP_{i}",offset=i);obs.append(row);actions.append("insert_four" if i==0 else "step\t1")
        a=row["a_count"];b=row["b_count"];c=row["chest_count"];out=last_a-a;inc=c-last_c
        check(out in (0,1) and inc in (0,1) and b==last_b+out-inc and integer(s["observed_a_out"],out) and integer(s["observed_chest_in"],inc),"observed edge balance")
        if out:ao.append(i)
        if inc:ci.append(i)
        if out and inc:both.append(i)
        if a==0 and empty is None:empty=i
        if a==b==0 and drained is None:drained=i
        last_a,last_b,last_c=a,b,c
    check(obs[1]["a_count"]==4 and obs[1]["b_count"]==obs[1]["chest_count"]==obs[1]["a_cooldown"]==obs[1]["b_cooldown"]==0,"frozen insertion result")
    check(ao==A_OUT and ci==C_IN and both==[] and empty==25 and drained==32 and ints(t["observed_a_out_offsets_ticks"],A_OUT) and
          ints(t["observed_chest_in_offsets_ticks"],C_IN) and ints(t["coincident_edge_offsets_ticks"],[]) and integer(t["first_a_empty_offset_ticks"],25) and integer(t["first_drained_offset_ticks"],32),"observed edge timing")
    check(t["unfreeze_response"]=="The game is running normally","unfreeze");settle(t["post_unfreeze_settle"],20)
    ft=freeze(t["final_freeze"]);dt=ft-(start+34);check(20<=dt<=4096,"bounded settle time")
    final=sample(t["final"],ft,"MCHEADLESS_CHAIN_FINAL");settled(final)
    return start,actions+[f"step\t{dt}"],obs+[final]
def model(binary,start,actions):
    request=f"CHAIN1\t{start}\n"+"\n".join(actions)+"\n"
    p=subprocess.run([str(binary.resolve(strict=True))],input=request,capture_output=True,text=True,encoding="utf-8",timeout=10)
    check(p.returncode==0 and len(p.stdout.encode("utf-8"))<=65536,"native predictor")
    r=json.loads(p.stdout,object_pairs_hook=no_dups,parse_constant=invalid_constant)
    exact(r,"schema_version scope schedule_parity observations","native root")
    check(integer(r["schema_version"],1) and r["scope"]==SCOPE and r["schedule_parity"] is True,"native scope")
    out=r["observations"];check(type(out) is list and len(out)==len(actions),"native count")
    for i,o in enumerate(out):
        exact(o,"game_time "+CONTENT,"native observation");check(bounded(o["game_time"],0,2**64-1),"native clock");content(o,initial=i==0)
    return out
def saved(run,dir,phase,final,temporal):
    check(run.get("phase")==phase and run.get("reported_server_version")=="1.21.8" and run.get("ready") is True and run.get("save_flush") is True and
          integer(run.get("exit_code"),0),"official clean stop")
    if phase=="restart":
        settle(run.get("settle"),20);rt=freeze(run.get("freeze"))
        check(rt>=final["game_time"]+20,"restart clock")
        final=sample(run.get("restart"),rt,"MCHEADLESS_CHAIN_RESTART");settled(final)
    v=run.get("saved_state")
    exact(v,"phase target_cells_verified margin_block_cells_verified non_air block_entities_verified a_count b_count chest_count a_cooldown b_cooldown live_frozen_cooldowns saved_cooldowns_equal_live matching_temporal_sample_offsets_ticks snapshot_file sha256","saved aggregate")
    name=f"hopper-chain-private-{phase}-x0-y192-z0.json"
    check(v["phase"]==phase and v["snapshot_file"]==name and all(integer(v[k],n) for k,n in [("target_cells_verified",4096),("margin_block_cells_verified",110592),("non_air",6),("block_entities_verified",3),("a_count",0),("b_count",0),("chest_count",4)]),"saved audit counts")
    live=[final["a_cooldown"],final["b_cooldown"]];pair=[v["a_cooldown"],v["b_cooldown"]]
    check(all(bounded(x,-1,80) for x in pair) and ints(v["live_frozen_cooldowns"],live) and v["saved_cooldowns_equal_live"] is (pair==live),"saved/live cooldown distinction")
    matches=[s["offset_ticks"] for s in temporal if s["a_count"]==s["b_count"]==0 and s["chest_count"]==4 and [s["a_cooldown"],s["b_cooldown"]]==pair]
    check(ints(v["matching_temporal_sample_offsets_ticks"],matches),"saved pair matches observed offsets")
    s,digest=load(dir/name);check(digest==v["sha256"],"snapshot digest");check(type(s) is dict and set(s)==set(BASE+["block_entities"]),"saved section fields")
    base=validate({k:s[k] for k in BASE});check(ints(base["origin"],ORIGIN),"origin")
    for i,j in enumerate(base["states"]):
        p=[i%16,192+i//256,(i//16)%16];e={"id":"minecraft:air","properties":{}}
        if p in FLOORS:e={"id":"minecraft:stone","properties":{}}
        if p in (A,B):e={"id":"minecraft:hopper","properties":HP}
        if p==C:e={"id":"minecraft:chest","properties":CP}
        check(base["palette"][j]==e,"saved block state")
    be=s["block_entities"];check(type(be) is list and len(be)==3,"saved typed entities")
    for i,(ent,pos,key,n) in enumerate(zip(be,[A,B,C],["a","b","chest"],[0,0,4])):
        exact(ent,"id position items transfer_cooldown","typed entity")
        check(ent["id"]==("minecraft:chest" if i==2 else "minecraft:hopper") and ints(ent["position"],pos),"saved identity")
        check(ent["transfer_cooldown"] is None if i==2 else integer(ent["transfer_cooldown"],pair[i]),"saved typed cooldown")
        check(items(ent["items"],n)==final[key+"_items"],"saved inventory")
    return {"phase":phase,"saved_cooldowns":pair,"live_frozen_cooldowns":live,"saved_cooldowns_equal_live":pair==live,"matching_temporal_sample_offsets_ticks":matches}
def execute(binary,report,snapshots):
    r,_=load(report);check(type(r) is dict and integer(r.get("schema_version"),1) and r.get("fixture")=="hopper-chain-temporal" and
          r.get("scope")=="dedicated_server_no_players_no_rendering" and r.get("result_scope")=="temporal_and_inventories_exact_saved_cooldowns_observed_separately" and r.get("status")=="pass","official report")
    jar=r.get("jar");check(type(jar) is dict and jar.get("version")=="1.21.8" and jar.get("sha1")=="6bce4ef400e4efaa63a13d5e6f6b500be969ef81" and
          jar.get("sha256")=="2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7" and integer(jar.get("size_bytes"),57555044),"official pin")
    check(r.get("settings")==SETTINGS,"loopback online-mode fixture settings")
    geo=r.get("geometry");exact(geo,"origin margin_origin margin_dimensions floors hopper_a hopper_b hopper_properties chest chest_properties insert_item insert_count","geometry")
    check(ints(geo["origin"],ORIGIN) and ints(geo["margin_origin"],[-16,176,-16]) and ints(geo["margin_dimensions"],[48]*3) and
          type(geo["floors"]) is list and len(geo["floors"])==3 and all(ints(a,b) for a,b in zip(geo["floors"],FLOORS)) and ints(geo["hopper_a"],A) and ints(geo["hopper_b"],B) and
          ints(geo["chest"],C) and geo["hopper_properties"]==HP and geo["chest_properties"]==CP and geo["insert_item"]=="minecraft:stone" and integer(geo["insert_count"],4),"fixture geometry")
    runs=r.get("runs");check(type(runs) is list and len(runs)==2 and all(type(x) is dict for x in runs),"official runs")
    start,actions,obs=trace(runs[0].get("timeline"))
    predicted=model(binary,start,actions);mismatch=sum(a!=b for a,b in zip(obs,predicted))
    saved_proofs=[saved(x,snapshots,phase,obs[-1],runs[0]["timeline"]["samples"]) for x,phase in zip(runs,["temporal","restart"])]
    storage=all(p["saved_cooldowns_equal_live"] for p in saved_proofs);check(r.get("saved_cooldown_persistence_exact") is storage,"aggregate saved cooldown equality")
    return {"schema_version":1,"status":"pass" if mismatch==0 else "rejected","scope":SCOPE,
            "temporal_observations_compared":len(obs),"state_mismatches":mismatch,"schedule_parity":True,
            "initial_game_time":start,"last_frozen_game_time":obs[-1]["game_time"],"a_out_offsets_ticks":A_OUT,"chest_in_offsets_ticks":C_IN,
            "first_a_empty_offset_ticks":25,"first_drained_offset_ticks":32,"actual_restart_settled_inventory_and_live_cooldowns_verified":True,
            "actual_final_block_cells_compared":8192,"actual_saved_block_entities_verified":6,"margin_block_cells_cross_checked":221184,
            "actual_saved_cooldown_persistence_exact":storage,"saved_cooldown_observations":saved_proofs,"native_pending_cooldown_persistence_verified":False}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--model-bin",required=True,type=pathlib.Path)
    p.add_argument("--report",required=True,type=pathlib.Path);p.add_argument("--snapshots",required=True,type=pathlib.Path);a=p.parse_args()
    try:r=execute(a.model_bin,a.report,a.snapshots)
    except (Invalid,ValueError,KeyError,TypeError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","scope":SCOPE,"reason":"invalid_actual_reference_or_native_protocol"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
