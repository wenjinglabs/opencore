#!/usr/bin/env python3
"""Strict independent Rust predictor comparison for the actual isolated furnace fixture."""
import argparse,hashlib,json,math,pathlib,subprocess,sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"mc-headless"/"rust-adapter"))
from adapter import validate,Invalid,check,no_dups
SCOPE="isolated_single_furnace_recipe_observed_subset"
BASE="schema_version origin dimensions order palette states properties_preserved".split()
ORIGIN=[0,192,0];FURNACE=[8,201,8];FLOOR=[8,200,8]
IDS=["minecraft:cobblestone","minecraft:coal","minecraft:stone"]
FIELDS={"cook_spent":"cooking_time_spent","cook_total":"cooking_total_time","fuel_remaining":"lit_time_remaining","fuel_total":"lit_total_time"}
OFFSETS=[0,1,65,129,193,198,199,200,201,202]
COMMANDS=[f"item replace block 8 201 8 container.{i} with {IDS[i]} 1" for i in range(2)]
COUNTS=["input_count","fuel_count","output_count"]
SETTINGS={"enable-query":"false","enable-rcon":"false","enable-status":"false","enforce-whitelist":"true",
          "online-mode":"true","server-ip":"127.0.0.1","server-port":"0","white-list":"true"}
JAR_SHA256="2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7"
OBS_KEYS="game_time items input_count fuel_count output_count counters lit"
def invalid_constant(_):raise Invalid("nonfinite")
def load(path):
    with path.open("rb") as f:raw=f.read(2*1024*1024+1)
    check(0<len(raw)<=2*1024*1024,"file size")
    return json.loads(raw,object_pairs_hook=no_dups,parse_constant=invalid_constant),hashlib.sha256(raw).hexdigest()
def exact(v,keys,label):check(type(v) is dict and set(v)==set(keys.split()),label)
def integer(v,n):return type(v) is int and v==n
def ints(a,b):return type(a) is list and len(a)==len(b) and all(integer(x,y) for x,y in zip(a,b))
def bounded(v,lo,hi):return type(v) is int and lo<=v<=hi
def typed_item(i):return {"slot":i,"id":IDS[i],"count":1}
def items(v):
    check(type(v) is list and len(v)<=3,"typed items")
    counts=[0,0,0];last=-1
    for d in v:
        exact(d,"slot id count","stack fields")
        i=d["slot"];check(bounded(i,0,2) and i>last and d["id"]==IDS[i] and integer(d["count"],1),"typed unit stack")
        last=i;counts[i]=1
    return counts
def counters(v):
    exact(v," ".join(FIELDS),"typed counters")
    check(all(bounded(n,0,32767) for n in v.values()) and v["cook_spent"]<=v["cook_total"] and v["fuel_remaining"]<=v["fuel_total"],"short counter bounds")
    return v
def content(v,initial=False):
    counts=items(v["items"]);c=counters(v["counters"])
    check(all(integer(v[k],n) for k,n in zip(COUNTS,counts)),"typed counts")
    check(counts[0]+counts[2]==int(not initial),"one recipe input/output")
    check(type(v["lit"]) is bool and v["lit"]==(c["fuel_remaining"]>0),"lit/fuel consistency")
    return {k:v[k] for k in OBS_KEYS.split() if k!="game_time"}
def sample(v,t,token,initial=False,offset=None,prev=None):
    keys=OBS_KEYS+" contents_rechecked controls_verified token game_time_before game_time_after"
    if offset is not None:keys+=" offset_ticks"
    if prev is not None:keys+=" step"
    exact(v,keys,"sample schema")
    check(all(integer(v[k],t) for k in ("game_time","game_time_before","game_time_after")) and
          v["token"]==token and v["contents_rechecked"] is True and v["controls_verified"] is True,"frozen clock and contents")
    if offset is not None:check(integer(v["offset_ticks"],offset),"sample offset")
    if prev is not None:
        s=v["step"];n=t-prev;exact(s,"requested_ticks request response before_game_time after_game_time stable_game_time","step schema")
        check(1<=n<=64 and integer(s["requested_ticks"],n) and s["request"]==f"tick step {n}t" and
              s["response"]==f"Stepping {n} tick(s)" and integer(s["before_game_time"],prev) and
              integer(s["after_game_time"],t) and integer(s["stable_game_time"],t),"exact command/refreeze")
    return {"game_time":t,**content(v,initial)}
def freeze(v):
    exact(v,"response stable_game_time","freeze")
    check(v["response"]=="The game is frozen" and bounded(v["stable_game_time"],0,2**63-1),"freeze evidence")
    return v["stable_game_time"]
def settle(v,n):
    exact(v,"reported_tps reported_mspt wall_ms requested_ticks","settle report")
    check(integer(v["requested_ticks"],n) and all(type(v[k]) in (int,float) and 0<v[k]<1e9 and math.isfinite(v[k]) for k in ("reported_tps","reported_mspt","wall_ms")),"settle counters")
def final_content(v):
    check(items(v["items"])==[0,0,1] and v["lit"] is False and counters(v["counters"])==
          {"cook_spent":0,"cook_total":200,"fuel_remaining":0,"fuel_total":1600},"settled state")
    return content(v)
def trace(t):
    exact(t,"counter_schema final final_freeze first_ignition_offset_ticks first_output_offset_ticks freeze initial insertion samples settle_remaining_fuel setup unfreeze_response","timeline")
    start=freeze(t["freeze"]);check(start<=2**63-4097,"bounded start")
    schema=t["counter_schema"];exact(schema," ".join(FIELDS),"counter schema")
    for k,name in FIELDS.items():
        d=schema[k];exact(d,"initial name tag","counter tag");check(d["name"]==name and d["tag"]=="short" and integer(d["initial"],0),"exact observed short counter tag")
    setup=t["setup"];exact(setup,"clear_changed_blocks_per_slab preload settle","setup");a=setup["clear_changed_blocks_per_slab"]
    check(type(a) is list and len(a)==6 and all(bounded(x,0,18432) for x in a),"controlled clear")
    settle(setup["preload"],40);settle(setup["settle"],40)
    initial=sample(t["initial"],start,"MCHEADLESS_FURNACE_INITIAL",initial=True)
    check(items(initial["items"])==[0,0,0] and all(n==0 for n in initial["counters"].values()),"empty initial")
    ins=t["insertion"];exact(ins,"commands ordered_barrier_verified game_time_before game_time_after","insertion")
    check(ins["commands"]==COMMANDS and ins["ordered_barrier_verified"] is True and
          integer(ins["game_time_before"],start) and integer(ins["game_time_after"],start),"frozen insert")
    ss=t["samples"];check(type(ss) is list and len(ss)==len(OFFSETS),"sample coverage")
    obs=[initial];actions=["observe"];prev=0
    for i,(s,off) in enumerate(zip(ss,OFFSETS)):
        obs.append(sample(s,start+off,f"MCHEADLESS_FURNACE_STEP_{off}",offset=off,prev=start+prev if i else None))
        actions.append("insert_recipe" if i==0 else f"step\t{off-prev}");prev=off
    check(items(obs[1]["items"])==[1,1,0] and obs[1]["counters"]["cook_total"]==200 and
          obs[1]["counters"]["fuel_remaining"]==0 and not obs[1]["lit"],"insertion")
    first_lit=next((off for off,o in zip(OFFSETS,obs[1:]) if o["lit"]),None)
    first_out=next((off for off,o in zip(OFFSETS,obs[1:]) if o["output_count"]),None)
    check(first_lit==1 and first_out==200 and integer(t["first_ignition_offset_ticks"],1) and integer(t["first_output_offset_ticks"],200),"observed exact boundaries")
    check(t["unfreeze_response"]=="The game is running normally","unfreeze")
    settle_ticks=obs[-1]["counters"]["fuel_remaining"]+20;settle(t["settle_remaining_fuel"],settle_ticks)
    ft=freeze(t["final_freeze"]);dt=ft-(start+OFFSETS[-1])
    check(settle_ticks<=dt<=4096,"bounded elapsed final clock")
    final=sample(t["final"],ft,"MCHEADLESS_FURNACE_FINAL");final_content(final)
    return start,actions+[f"step\t{dt}"],obs+[final]
def model(binary,start,actions):
    p=subprocess.run([str(binary.resolve(strict=True))],input=f"FUR1\t{start}\n"+"\n".join(actions)+"\n",capture_output=True,text=True,encoding="utf-8",timeout=10)
    check(p.returncode==0 and len(p.stdout.encode("utf-8"))<=65536,"native predictor")
    r=json.loads(p.stdout,object_pairs_hook=no_dups,parse_constant=invalid_constant)
    exact(r,"schema_version scope observations","native root")
    check(integer(r["schema_version"],1) and r["scope"]==SCOPE,"native scope")
    out=r["observations"];check(type(out) is list and len(out)==len(actions),"native count")
    for i,o in enumerate(out):
        exact(o,OBS_KEYS,"native observation");check(bounded(o["game_time"],0,2**64-1),"native clock");content(o,initial=i==0)
    return out
def saved(run,dir,phase,expected,last_clock):
    check(run.get("phase")==phase and run.get("reported_server_version")=="1.21.8" and run.get("ready") is True and
          run.get("save_flush") is True and integer(run.get("exit_code"),0),"official clean stop")
    if phase=="restart":
        settle(run.get("settle"),20);rt=freeze(run.get("freeze"))
        check(rt>=last_clock+20,"restart clock")
        restart=sample(run.get("restart"),rt,"MCHEADLESS_FURNACE_RESTART")
        check(final_content(restart)==expected,"restart final state")
    v=run.get("saved_state");exact(v,"block_entities_verified counters items margin_block_cells_verified non_air phase sha256 snapshot_file target_cells_verified","saved aggregate")
    name=f"furnace-private-{phase}-x0-y192-z0.json"
    check(v["phase"]==phase and v["snapshot_file"]==name and all(integer(v[k],e) for k,e in [
          ("block_entities_verified",1),("margin_block_cells_verified",110592),("non_air",2),("target_cells_verified",4096)]),"saved audit")
    check(items(v["items"])==[0,0,1] and counters(v["counters"])==expected["counters"],"saved aggregate typed state")
    s,digest=load(dir/name);check(digest==v["sha256"],"snapshot hash");check(type(s) is dict and set(s)==set(BASE+["block_entities"]),"snapshot fields")
    base=validate({k:s[k] for k in BASE});check(ints(base["origin"],ORIGIN),"target origin")
    for i,j in enumerate(base["states"]):
        p=[i%16,192+i//256,(i//16)%16];e={"id":"minecraft:air","properties":{}}
        if p==FLOOR:e={"id":"minecraft:stone","properties":{}}
        if p==FURNACE:e={"id":"minecraft:furnace","properties":{"facing":"north","lit":"false"}}
        check(base["palette"][j]==e,"saved block state")
    be=s["block_entities"];check(type(be) is list and len(be)==1,"block entity count")
    f=be[0];exact(f,"id position items counters","typed furnace block entity")
    check(f["id"]=="minecraft:furnace" and ints(f["position"],FURNACE) and items(f["items"])==[0,0,1] and
          counters(f["counters"])==expected["counters"],"saved typed furnace state")
    return 4096
def execute(binary,report,snapshots):
    r,_=load(report);check(type(r) is dict and integer(r.get("schema_version"),1) and r.get("fixture")=="furnace-temporal" and
          r.get("scope")=="dedicated_server_no_players_no_rendering" and r.get("status")=="pass","official report")
    jar=r.get("jar");check(type(jar) is dict and jar.get("version")=="1.21.8" and jar.get("sha1")=="6bce4ef400e4efaa63a13d5e6f6b500be969ef81" and jar.get("sha256")==JAR_SHA256 and integer(jar.get("size_bytes"),57555044),"official pin")
    check(r.get("settings")==SETTINGS,"loopback online-mode fixture settings")
    geo=r.get("geometry");exact(geo,"floor fuel furnace furnace_facing input margin_dimensions margin_origin origin output","geometry")
    check(ints(geo["floor"],FLOOR) and ints(geo["furnace"],FURNACE) and geo["furnace_facing"]=="north" and
          ints(geo["margin_dimensions"],[48]*3) and ints(geo["margin_origin"],[-16,176,-16]) and ints(geo["origin"],ORIGIN),"geometry")
    for i,k in enumerate(["input","fuel","output"]):
        x=geo[k];check(items([x])==[int(j==i) for j in range(3)],"geometry recipe")
    runs=r.get("runs");check(type(runs) is list and len(runs)==2 and all(type(v) is dict for v in runs),"run pair")
    start,actions,observed=trace(runs[0].get("timeline"));predicted=model(binary,start,actions)
    mismatch=sum(a!=b for a,b in zip(observed,predicted));final=final_content(observed[-1]);matches=final==content(predicted[-1])
    saved_cells=sum(saved(x,snapshots,phase,final,observed[-1]["game_time"]) for x,phase in zip(runs,["temporal","restart"]))
    return {"schema_version":1,"status":"pass" if mismatch==0 and matches else "rejected","scope":SCOPE,
            "temporal_observations_compared":len(observed),"sampled_step_commands":len(OFFSETS)-1,
            "state_mismatches":mismatch,"initial_game_time":start,"final_observed_game_time":observed[-1]["game_time"],
            "ignition_offset_ticks":1,"output_offset_ticks":200,"settled_final_state_match":matches,
            "actual_restart_settled_state_match":True,"actual_final_block_cells_compared":saved_cells,
            "actual_saved_block_entities_verified":2,"margin_block_cells_cross_checked":221184,
            "native_pending_cook_or_fuel_persistence_verified":False}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--model-bin",required=True,type=pathlib.Path)
    p.add_argument("--report",required=True,type=pathlib.Path);p.add_argument("--snapshots",required=True,type=pathlib.Path);a=p.parse_args()
    try:r=execute(a.model_bin,a.report,a.snapshots)
    except (Invalid,ValueError,KeyError,TypeError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","scope":SCOPE,"reason":"invalid_actual_reference_or_native_protocol"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
