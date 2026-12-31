#!/usr/bin/env python3
"""Compare actual frozen powered hopper live states; audit saved CD separately."""
import argparse,hashlib,json,math,pathlib,subprocess,sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"mc-headless"/"rust-adapter"))
from adapter import validate,Invalid,check,no_dups
SCOPE="isolated_powered_hopper_observed_subset"
BASE="schema_version origin dimensions order palette states properties_preserved".split()
ORIGIN=[0,192,0];H=[8,201,8];C=[9,201,8];SOURCE=[7,201,8];FLOORS=[[x,200,8] for x in (8,9)]
HP={"enabled":"true","facing":"east"};CP={"facing":"north","type":"single","waterlogged":"false"}
RESUME=[1,9,17];CONTENT="hopper_count chest_count hopper_items chest_items transfer_cooldown source_present hopper_enabled"
SETTINGS={"enable-query":"false","enable-rcon":"false","enable-status":"false","enforce-whitelist":"true",
          "online-mode":"true","server-ip":"127.0.0.1","server-port":"0","white-list":"true"}
PREFIX="MCHEADLESS_POWERED_HOPPER_"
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
    check(len(v)==1,"single observed stack");x=v[0];exact(x,"slot id count","stack fields")
    check(integer(x["slot"],0) and x["id"]=="minecraft:stone" and integer(x["count"],n),"typed observed stack")
    return [{"slot":0,"id":"minecraft:stone","count":n}]
def content(s,initial=False):
    h,c=s["hopper_count"],s["chest_count"];items(s["hopper_items"],h);items(s["chest_items"],c)
    check(h+c==(0 if initial else 4) and bounded(s["transfer_cooldown"],0,8),"conservation/cooldown")
    check(type(s["source_present"]) is bool and type(s["hopper_enabled"]) is bool and s["source_present"] is not s["hopper_enabled"],"powered/enabled state")
    return {k:s[k] for k in CONTENT.split()}
def sample(s,t,token,power,initial=False,global_offset=None,phase_offset=None):
    fields="game_time game_time_before game_time_after token contents_rechecked controls_verified "+CONTENT
    if global_offset is not None:fields+=" offset_ticks phase_offset_ticks"
    if phase_offset is not None and phase_offset>0:fields+=" step"
    exact(s,fields,"sample schema")
    check(s["token"]==PREFIX+token and all(integer(s[k],t) for k in ("game_time","game_time_before","game_time_after")) and
          s["contents_rechecked"] is True and s["controls_verified"] is True and s["source_present"] is power and s["hopper_enabled"] is (not power),"frozen bracket/control")
    if global_offset is not None:check(integer(s["offset_ticks"],global_offset) and integer(s["phase_offset_ticks"],phase_offset),"phase/global offset")
    if phase_offset is not None and phase_offset>0:
        st=s["step"];exact(st,"request response before_game_time after_game_time stable_game_time","step schema")
        check(st["request"]=="tick step 1t" and st["response"]=="Stepping 1 tick(s)" and integer(st["before_game_time"],t-1) and
              integer(st["after_game_time"],t) and integer(st["stable_game_time"],t),"one tick/refreeze")
    return {"game_time":t,**content(s,initial)}
def freeze(s):
    exact(s,"response stable_game_time","freeze")
    check(s["response"]=="The game is frozen" and bounded(s["stable_game_time"],0,2**63-1),"freeze evidence")
    return s["stable_game_time"]
def settle(s,n):
    exact(s,"requested_ticks reported_tps reported_mspt wall_ms","settle metadata")
    check(integer(s["requested_ticks"],n) and all(type(s[k]) in (int,float) and 0<s[k]<1e9 and math.isfinite(s[k]) for k in ("reported_tps","reported_mspt","wall_ms")),"settle request")
def settled(s):
    v=content(s);check(v["hopper_count"]==0 and v["chest_count"]==4 and v["transfer_cooldown"]==0 and not v["source_present"],"settled live state")
    return v
def toggle(s,t,power):
    exact(s,"source_present game_time_before game_time_after response","power transition")
    check(s["source_present"] is power and s["response"]=="Changed the block at 7, 201, 8" and integer(s["game_time_before"],t) and integer(s["game_time_after"],t),"frozen source transition")
def trace(t):
    exact(t,"setup freeze initial insertion before_power_samples power_on powered_samples power_off resume_samples initial_transfer_offset_ticks first_powered_cooldown_nonpositive_phase_offset_ticks powered_hold_after_expiry_ticks resume_transfer_phase_offsets_ticks first_resume_transfer_phase_offset_ticks first_drained_phase_offset_ticks first_drained_offset_ticks unfreeze_response post_unfreeze_settle final_freeze final","timeline schema")
    setup=t["setup"];exact(setup,"preload settle clear_changed_blocks_per_slab","setup")
    clear=setup["clear_changed_blocks_per_slab"];check(type(clear) is list and len(clear)==6 and all(bounded(x,0,18432) for x in clear),"controlled clear")
    settle(setup["preload"],40);settle(setup["settle"],40)
    start=freeze(t["freeze"]);check(start<=2**63-4097,"bounded start")
    initial=sample(t["initial"],start,"INITIAL",False,True);check(initial["transfer_cooldown"]==0,"initial cooldown")
    ins=t["insertion"];exact(ins,"request ordered_barrier_verified game_time_before game_time_after","insertion")
    check(ins["request"]=="item replace block 8 201 8 container.0 with minecraft:stone 4" and ins["ordered_barrier_verified"] is True and
          integer(ins["game_time_before"],start) and integer(ins["game_time_after"],start),"frozen insertion")
    toggle(t["power_on"],start+1,True);toggle(t["power_off"],start+11,False)
    obs=[initial];actions=["observe"];native_rows=[]
    for key,name,base,n,power,first_action in [("before_power_samples","BEFORE",0,2,False,"insert_four"),
         ("powered_samples","LOCKED",1,11,True,"power_on"),("resume_samples","RESUME",11,20,False,"power_off")]:
        ss=t[key];check(type(ss) is list and len(ss)==n,"exact phase sample coverage")
        phase=[]
        for i,s in enumerate(ss):
            row=sample(s,start+base+i,f"{name}_{i}",power,global_offset=base+i,phase_offset=i)
            obs.append(row);phase.append(row);actions.append(first_action if i==0 else "step\t1")
        native_rows.append(phase)
    before,locked,resume=native_rows
    check([x["hopper_count"] for x in before]==[4,3] and [x["chest_count"] for x in before]==[0,1] and
          [x["transfer_cooldown"] for x in before]==[0,8],"first transfer")
    check(all(x["hopper_count"]==3 and x["chest_count"]==1 for x in locked) and
          [x["transfer_cooldown"] for x in locked]==list(range(8,-1,-1))+[0,0],"no powered transfers/cooldown expiration")
    check(resume[0]["hopper_count"]==3 and resume[0]["chest_count"]==1 and resume[0]["transfer_cooldown"]==0,"no immediate frozen transfer")
    inc=[resume[i]["chest_count"]-resume[i-1]["chest_count"] for i in range(1,len(resume))]
    check(all(d in (0,1) for d in inc) and [i+1 for i,n in enumerate(inc) if n]==RESUME,"resume transfer cadence")
    drained=next((i for i,x in enumerate(resume) if x["hopper_count"]==0),None)
    check(drained==17 and ints(t["resume_transfer_phase_offsets_ticks"],RESUME) and all(integer(t[k],n) for k,n in [
        ("initial_transfer_offset_ticks",1),("first_powered_cooldown_nonpositive_phase_offset_ticks",8),("powered_hold_after_expiry_ticks",2),
        ("first_resume_transfer_phase_offset_ticks",1),("first_drained_phase_offset_ticks",17),("first_drained_offset_ticks",28)]),"exact phase summaries")
    check(t["unfreeze_response"]=="The game is running normally","unfreeze");settle(t["post_unfreeze_settle"],20)
    ft=freeze(t["final_freeze"]);dt=ft-(start+30);check(20<=dt<=4096,"bounded settle time")
    final=sample(t["final"],ft,"FINAL",False);settled(final)
    return start,actions+[f"step\t{dt}"],obs+[final]
def model(binary,start,actions):
    p=subprocess.run([str(binary.resolve(strict=True))],input=f"PWR1\t{start}\n"+"\n".join(actions)+"\n",capture_output=True,text=True,encoding="utf-8",timeout=10)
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
        check(rt>=final["game_time"]+20,"restart clock");final=sample(run.get("restart"),rt,"RESTART",False);settled(final)
    v=run.get("saved_state")
    exact(v,"phase target_cells_verified margin_block_cells_verified non_air block_entities_verified hopper_count chest_count transfer_cooldown live_frozen_cooldown saved_cooldown_equal_live matching_temporal_sample_tokens snapshot_file sha256","saved aggregate")
    name=f"powered-hopper-private-{phase}-x0-y192-z0.json"
    check(v["phase"]==phase and v["snapshot_file"]==name and all(integer(v[k],n) for k,n in [
        ("target_cells_verified",4096),("margin_block_cells_verified",110592),("non_air",4),("block_entities_verified",2),("hopper_count",0),("chest_count",4)]),"saved audit counts")
    live=final["transfer_cooldown"];stored=v["transfer_cooldown"]
    check(bounded(stored,-1,80) and integer(v["live_frozen_cooldown"],live) and v["saved_cooldown_equal_live"] is (stored==live),"saved/live cooldown distinction")
    ts=temporal["before_power_samples"]+temporal["powered_samples"]+temporal["resume_samples"]+[temporal["final"]]
    matches=[s["token"] for s in ts if s["hopper_count"]==0 and s["chest_count"]==4 and s["transfer_cooldown"]==stored]
    check(type(v["matching_temporal_sample_tokens"]) is list and v["matching_temporal_sample_tokens"]==matches,"saved CD matches observed tokens")
    s,digest=load(dir/name);check(digest==v["sha256"],"snapshot digest");check(type(s) is dict and set(s)==set(BASE+["block_entities"]),"saved section fields")
    base=validate({k:s[k] for k in BASE});check(ints(base["origin"],ORIGIN),"origin")
    for i,j in enumerate(base["states"]):
        p=[i%16,192+i//256,(i//16)%16];e={"id":"minecraft:air","properties":{}}
        if p in FLOORS:e={"id":"minecraft:stone","properties":{}}
        if p==H:e={"id":"minecraft:hopper","properties":HP}
        if p==C:e={"id":"minecraft:chest","properties":CP}
        check(base["palette"][j]==e,"saved block state")
    be=s["block_entities"];check(type(be) is list and len(be)==2,"saved typed entities")
    for i,(ent,pos,key,n) in enumerate(zip(be,[H,C],["hopper","chest"],[0,4])):
        exact(ent,"id position items transfer_cooldown","typed entity")
        check(ent["id"]==("minecraft:chest" if i else "minecraft:hopper") and ints(ent["position"],pos),"saved identity")
        check(ent["transfer_cooldown"] is None if i else integer(ent["transfer_cooldown"],stored),"saved typed cooldown")
        check(items(ent["items"],n)==final[key+"_items"],"saved inventory")
    return {"phase":phase,"saved_cooldown":stored,"live_frozen_cooldown":live,"saved_cooldown_equal_live":stored==live,"matching_temporal_sample_tokens":matches}
def execute(binary,report,snapshots):
    r,_=load(report);check(type(r) is dict and integer(r.get("schema_version"),1) and r.get("fixture")=="powered-hopper-temporal" and
          r.get("scope")=="dedicated_server_no_players_no_rendering" and r.get("result_scope")=="live_temporal_and_inventories_exact_saved_cooldown_observed_separately" and r.get("status")=="pass","official report")
    jar=r.get("jar");check(type(jar) is dict and jar.get("version")=="1.21.8" and jar.get("sha1")=="6bce4ef400e4efaa63a13d5e6f6b500be969ef81" and
          jar.get("sha256")=="2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7" and integer(jar.get("size_bytes"),57555044),"official pin")
    check(r.get("settings")==SETTINGS,"loopback online-mode fixture settings")
    geo=r.get("geometry");exact(geo,"origin margin_origin margin_dimensions floors hopper hopper_facing chest chest_properties insert_item insert_count power_source source_block","geometry")
    check(ints(geo["origin"],ORIGIN) and ints(geo["margin_origin"],[-16,176,-16]) and ints(geo["margin_dimensions"],[48]*3) and
          type(geo["floors"]) is list and len(geo["floors"])==2 and all(ints(a,b) for a,b in zip(geo["floors"],FLOORS)) and ints(geo["hopper"],H) and
          ints(geo["chest"],C) and geo["hopper_facing"]=="east" and geo["chest_properties"]==CP and geo["insert_item"]=="minecraft:stone" and integer(geo["insert_count"],4) and
          ints(geo["power_source"],SOURCE) and geo["source_block"]=="minecraft:redstone_block","fixture geometry")
    runs=r.get("runs");check(type(runs) is list and len(runs)==2 and all(type(x) is dict for x in runs),"official runs")
    temporal=runs[0].get("timeline");start,actions,obs=trace(temporal);predicted=model(binary,start,actions)
    mismatch=sum(a!=b for a,b in zip(obs,predicted))
    saved_proofs=[saved(x,snapshots,phase,obs[-1],temporal) for x,phase in zip(runs,["temporal","restart"])]
    storage=all(p["saved_cooldown_equal_live"] for p in saved_proofs);check(r.get("saved_cooldown_persistence_exact") is storage,"aggregate saved cooldown equality")
    return {"schema_version":1,"status":"pass" if mismatch==0 else "rejected","scope":SCOPE,
            "temporal_observations_compared":len(obs),"state_mismatches":mismatch,"schedule_parity":True,
            "initial_game_time":start,"last_frozen_game_time":obs[-1]["game_time"],"initial_transfer_offset_ticks":1,"locked_ticks":10,
            "locked_no_transfer":True,"lock_cooldown_expired_phase_offset_ticks":8,"first_resume_transfer_phase_offset_ticks":1,
            "resume_transfer_offsets_ticks":RESUME,"first_drained_offset_ticks":28,"actual_restart_settled_inventory_and_live_cooldown_verified":True,
            "actual_final_block_cells_compared":8192,"actual_saved_block_entities_verified":4,"margin_block_cells_cross_checked":221184,
            "actual_saved_cooldown_persistence_exact":storage,"saved_cooldown_observations":saved_proofs,"native_pending_cooldown_persistence_verified":False}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--model-bin",required=True,type=pathlib.Path)
    p.add_argument("--report",required=True,type=pathlib.Path);p.add_argument("--snapshots",required=True,type=pathlib.Path);a=p.parse_args()
    try:r=execute(a.model_bin,a.report,a.snapshots)
    except (Invalid,ValueError,KeyError,TypeError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","scope":SCOPE,"reason":"invalid_actual_reference_or_native_protocol"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
