#!/usr/bin/env python3
"""Strict mixed-item settled comparator reference, exact authored stages."""
import argparse,json,pathlib,subprocess,sys
# Share exact section/provenance and same physical circuit helpers from
# homogeneous reference; never reuse its stone-only slot assumptions.
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"comparator-reference"))
from verify_comparator import (load,exact,integer,ints,bounded,settle,freeze,desired,
    invalid_constant,BASE,ORIGIN,CHEST,COMP,DUST,LAMP,FLOORS,SETTINGS,Invalid,check,validate,no_dups)
SCOPE="isolated_three_plain_item_comparator_settled_subset"
PREFIX="MCHEADLESS_MIXED_COMPARATOR_"
LIMITS={"minecraft:stone":64,"minecraft:egg":16,"minecraft:wooden_shovel":1}
STONE="minecraft:stone";EGG="minecraft:egg";SHOVEL="minecraft:wooden_shovel"
CONTENT="item_count stack_count comparator_output dust_power comparator_powered lamp_lit items"
def item(slot,id,count):return {"slot":slot,"id":id,"count":count}
def stages():
    triple=[item(0,STONE,64),item(1,EGG,16),item(2,SHOVEL,1)]
    full=[item(i,id,LIMITS[id]) for i,id in enumerate([STONE,EGG,SHOVEL]*9)]
    near=[{**s,"count":15} if s["slot"]==1 else s.copy() for s in full]
    return [
        ("empty",[]),("stone_two",[item(0,STONE,2)]),("egg_two",[item(0,EGG,2)]),
        ("shovel_two",[item(0,SHOVEL,1),item(1,SHOVEL,1)]),
        ("stone64_egg14",[item(0,STONE,64),item(1,EGG,14)]),
        ("stone64_egg15",[item(0,STONE,64),item(1,EGG,15)]),
        ("mixed_triple",triple),("mixed_near_full",near),("mixed_full",full),("empty_again",[]),("mixed_triple_again",triple)]
def items(v,e):
    check(type(v) is list and len(v)==len(e),"slot coverage")
    prev=-1
    for a,b in zip(v,e):
        exact(a,"slot id count","typed slot fields")
        i=a["id"];slot=a["slot"];n=a["count"]
        check(type(i) is str and i in LIMITS and bounded(slot,0,26) and slot>prev and bounded(n,1,LIMITS[i]) and
              integer(slot,b["slot"]) and integer(n,b["count"]) and i==b["id"],"exact authored item/limit/slot")
        prev=slot
    return e
def normalized(e):return sum(s["count"]*64//LIMITS[s["id"]] for s in e)
def content(s,e):
    items(s["items"],e);n=sum(x["count"] for x in e)
    check(integer(s["item_count"],n) and integer(s["stack_count"],len(e)),"typed counts")
    sig=s["comparator_output"];check(bounded(sig,0,15) and integer(s["dust_power"],sig) and
          s["comparator_powered"] is (sig>0) and s["lamp_lit"] is (sig>0),"actual circuit consistency")
    return {k:s[k] for k in CONTENT.split()}
def sample(s,t,token,label,e,index=None):
    fields="token game_time game_time_before game_time_after controls_verified contents_rechecked label "+CONTENT
    if index is not None:fields+=" stage_index"
    exact(s,fields,"sample schema")
    check(s["token"]==PREFIX+token and s["label"]==label and all(integer(s[k],t) for k in ("game_time","game_time_before","game_time_after")) and
          s["controls_verified"] is True and s["contents_rechecked"] is True,"frozen bracket/controls")
    if index is not None:check(integer(s["stage_index"],index),"stage index")
    return content(s,e)
def commands(a,b):
    prev={s["slot"]:(s["id"],s["count"]) for s in a};nxt={s["slot"]:(s["id"],s["count"]) for s in b};out=[]
    for slot in range(27):
        old=prev.get(slot);new=nxt.get(slot)
        if old!=new:
            cmd=f"item replace block 8 201 8 container.{slot} with "+(f"{new[0]} {new[1]}" if new else "minecraft:air");out.append(cmd)
    return out
def trace(t):
    exact(t,"setup initial_freeze counter_schema samples edits","timeline schema")
    setup=t["setup"];exact(setup,"preload settle clear_changed_blocks_per_slab","setup")
    clear=setup["clear_changed_blocks_per_slab"];check(type(clear) is list and len(clear)==6 and all(bounded(x,0,18432) for x in clear),"controlled clear")
    settle(setup["preload"],40);settle(setup["settle"],40)
    clock=freeze(t["initial_freeze"]);schema=t["counter_schema"];exact(schema,"name tag initial","counter tag")
    check(schema["name"]=="OutputSignal" and schema["tag"]=="int" and integer(schema["initial"],0),"typed actual output field")
    ss=t["samples"];eds=t["edits"];st=stages()
    check(type(ss) is list and len(ss)==len(st) and type(eds) is list and len(eds)==len(st)-1,"sample and edits")
    obs=[]
    for i,(s,(label,e)) in enumerate(zip(ss,st)):
        if i:
            ed=eds[i-1];prev=st[i-1][1]
            exact(ed,"stage_index commands ordered_barrier_verified frozen_inventory_verified game_time_before game_time_after unfreeze_response settle freeze","frozen edit")
            check(integer(ed["stage_index"],i) and ed["commands"]==commands(prev,e) and ed["ordered_barrier_verified"] is True and
                  ed["frozen_inventory_verified"] is True and integer(ed["game_time_before"],clock) and integer(ed["game_time_after"],clock) and
                  ed["unfreeze_response"]=="The game is running normally","exact authored inventory edit")
            settle(ed["settle"],40);next_clock=freeze(ed["freeze"]);check(next_clock>=clock+40,"settle elapsed");clock=next_clock
        obs.append(sample(s,clock,f"STAGE_{i}",label,e,i))
    sig=[x["comparator_output"] for x in obs]
    check(sig[0]==sig[9]==0 and any(s>0 for s in sig) and sig[6]==sig[-1],"not inert/repeated stage output")
    return obs,clock
def model(binary):
    st=stages();req="MIX1\nobserve\n"+"\n".join("settled"+"".join(f"\t{s['slot']},{s['id']},{s['count']}" for s in e) for _,e in st[1:])+"\n"
    p=subprocess.run([str(binary.resolve(strict=True))],input=req,capture_output=True,text=True,encoding="utf-8",timeout=10)
    check(p.returncode==0 and len(p.stdout.encode("utf-8"))<=65536,"native predictor")
    r=json.loads(p.stdout,object_pairs_hook=no_dups,parse_constant=invalid_constant)
    exact(r,"schema_version scope tally_parity observations","native root")
    check(integer(r["schema_version"],1) and r["scope"]==SCOPE and r["tally_parity"] is True,"native scope")
    out=r["observations"];check(type(out) is list and len(out)==len(st),"native count")
    obs=[]
    for o,(_,e) in zip(out,st):
        exact(o,CONTENT+" normalized_units","native observation")
        check(integer(o["normalized_units"],normalized(e)),"exact model rational sum")
        obs.append(content(o,e))
    return obs
def saved(run,dir,phase,final,clock):
    check(run.get("phase")==phase and run.get("reported_server_version")=="1.21.8" and run.get("ready") is True and run.get("save_flush") is True and
          integer(run.get("exit_code"),0),"official clean stop")
    label,e=stages()[-1]
    if phase=="restart":
        settle(run.get("settle"),40);rt=freeze(run.get("freeze"));check(rt>=clock+40,"restart clock")
        restart=sample(run.get("restart"),rt,"RESTART",label,e);check(restart==final,"restart settled state")
    sig=final["comparator_output"];v=run.get("saved_state")
    exact(v,"phase target_cells_verified margin_block_cells_verified non_air block_entities_verified item_count stack_count output_signal output_tag live_saved_exact snapshot_file sha256","saved aggregate")
    name=f"mixed-comparator-private-{phase}-x0-y192-z0.json"
    check(v["phase"]==phase and v["snapshot_file"]==name and v["live_saved_exact"] is True and v["output_tag"]=="int" and all(integer(v[k],n) for k,n in [
          ("target_cells_verified",4096),("margin_block_cells_verified",110592),("non_air",8),("block_entities_verified",2),
          ("item_count",81),("stack_count",3),("output_signal",sig)]),"saved audit")
    s,digest=load(dir/name);check(digest==v["sha256"],"snapshot digest");check(type(s) is dict and set(s)==set(BASE+["block_entities"]),"saved section fields")
    base=validate({k:s[k] for k in BASE});check(ints(base["origin"],ORIGIN),"origin")
    for i,j in enumerate(base["states"]):
        p=[i%16,192+i//256,(i//16)%16]
        check(base["palette"][j]==desired(p,sig),"saved block state")
    be=s["block_entities"];check(type(be) is list and len(be)==2,"saved block entities")
    a,b=be;exact(a,"id position items","chest BE");exact(b,"id position signal signal_field signal_tag","comparator BE")
    check(a["id"]=="minecraft:chest" and ints(a["position"],CHEST) and items(a["items"],e)==final["items"] and
          b["id"]=="minecraft:comparator" and ints(b["position"],COMP) and b["signal_field"]=="OutputSignal" and b["signal_tag"]=="int" and integer(b["signal"],sig),"saved typed inventory/signal")
    return 4096
def execute(binary,report,snapshots):
    r,_=load(report);check(type(r) is dict and integer(r.get("schema_version"),1) and r.get("fixture")=="mixed-chest-inventory-comparator" and
          r.get("scope")=="dedicated_server_no_players_no_rendering" and r.get("result_scope")=="observed_mixed_fullness_signal_no_formula_or_tick_assumption" and r.get("status")=="pass","official report")
    jar=r.get("jar");check(type(jar) is dict and jar.get("version")=="1.21.8" and jar.get("sha1")=="6bce4ef400e4efaa63a13d5e6f6b500be969ef81" and
          jar.get("sha256")=="2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7" and integer(jar.get("size_bytes"),57555044),"official pin")
    check(r.get("settings")==SETTINGS,"loopback online-mode fixture settings")
    geo=r.get("geometry");exact(geo,"origin margin_origin margin_dimensions floors chest comparator dust lamp comparator_facing comparator_mode authored_item_stack_limits slot_count stages settle_ticks","geometry")
    check(ints(geo["origin"],ORIGIN) and ints(geo["margin_origin"],[-16,176,-16]) and ints(geo["margin_dimensions"],[48]*3) and
          type(geo["floors"]) is list and len(geo["floors"])==4 and all(ints(a,b) for a,b in zip(geo["floors"],FLOORS)) and
          all(ints(geo[k],p) for k,p in (("chest",CHEST),("comparator",COMP),("dust",DUST),("lamp",LAMP))) and
          geo["comparator_facing"]=="west" and geo["comparator_mode"]=="compare" and integer(geo["slot_count"],27) and integer(geo["settle_ticks"],40),"fixture geometry")
    lim=geo["authored_item_stack_limits"];exact(lim," ".join(LIMITS),"stack limits");check(all(integer(lim[k],n) for k,n in LIMITS.items()),"exact declared limits")
    st=stages();g=geo["stages"];check(type(g) is list and len(g)==len(st),"authored stages")
    for x,(label,e) in zip(g,st):
        exact(x,"label items","authored stage");check(x["label"]==label and items(x["items"],e)==e,"exact stage inventory")
    runs=r.get("runs");check(type(runs) is list and len(runs)==2 and all(type(x) is dict for x in runs),"official runs")
    obs,clock=trace(runs[0].get("timeline"));predicted=model(binary);mismatch=sum(a!=b for a,b in zip(obs,predicted))
    cells=sum(saved(x,snapshots,phase,obs[-1],clock) for x,phase in zip(runs,["temporal","restart"]))
    return {"schema_version":1,"status":"pass" if mismatch==0 else "rejected","scope":SCOPE,"settled_observations_compared":len(obs),
            "state_mismatches":mismatch,"tally_parity":True,"stage_labels":[label for label,_ in st],
            "authored_item_counts":[sum(s["count"] for s in e) for _,e in st],"derived_model_normalized_units":[normalized(e) for _,e in st],
            "observed_signals":[x["comparator_output"] for x in obs],"predicted_signals":[x["comparator_output"] for x in predicted],
            "actual_restart_settled_state_verified":True,"actual_final_block_cells_compared":cells,"actual_saved_block_entities_verified":4,
            "margin_block_cells_cross_checked":221184,"native_pending_update_persistence_verified":False}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--model-bin",required=True,type=pathlib.Path)
    p.add_argument("--report",required=True,type=pathlib.Path);p.add_argument("--snapshots",required=True,type=pathlib.Path);a=p.parse_args()
    try:r=execute(a.model_bin,a.report,a.snapshots)
    except (Invalid,ValueError,KeyError,TypeError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","scope":SCOPE,"reason":"invalid_actual_reference_or_native_protocol"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
