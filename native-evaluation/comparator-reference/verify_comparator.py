#!/usr/bin/env python3
"""Strict settled homogeneous chest comparator actual reference comparison."""
import argparse,hashlib,json,math,pathlib,subprocess,sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"mc-headless"/"rust-adapter"))
from adapter import validate,Invalid,check,no_dups
SCOPE="isolated_homogeneous_stone_comparator_settled_subset"
BASE="schema_version origin dimensions order palette states properties_preserved".split()
ORIGIN=[0,192,0];CHEST=[8,201,8];COMP=[9,201,8];DUST=[10,201,8];LAMP=[11,201,8];FLOORS=[[x,200,8] for x in range(8,12)]
TOTALS=[0,1,64,123,124,864,1727,1728,0,124]
CONTENT="stone_count comparator_output dust_power comparator_powered lamp_lit items"
SETTINGS={"enable-query":"false","enable-rcon":"false","enable-status":"false","enforce-whitelist":"true",
          "online-mode":"true","server-ip":"127.0.0.1","server-port":"0","white-list":"true"}
PREFIX="MCHEADLESS_COMPARATOR_"
def invalid_constant(_):raise Invalid("nonfinite")
def load(path):
    with path.open("rb") as f:raw=f.read(2*1024*1024+1)
    check(0<len(raw)<=2*1024*1024,"file length")
    return json.loads(raw,object_pairs_hook=no_dups,parse_constant=invalid_constant),hashlib.sha256(raw).hexdigest()
def exact(v,keys,label):check(type(v) is dict and set(v)==set(keys.split()),label)
def integer(v,n):return type(v) is int and v==n
def ints(v,e):return type(v) is list and len(v)==len(e) and all(integer(a,b) for a,b in zip(v,e))
def bounded(v,lo,hi):return type(v) is int and lo<=v<=hi
def expected_items(total):
    check(bounded(total,0,1728),"total bound")
    return [{"slot":i,"count":min(64,total-64*i),"id":"minecraft:stone"} for i in range((total+63)//64)]
def items(v,total):
    e=expected_items(total);check(type(v) is list and len(v)==len(e),"slot coverage")
    for a,b in zip(v,e):
        exact(a,"slot count id","typed slot fields")
        check(integer(a["slot"],b["slot"]) and integer(a["count"],b["count"]) and a["id"]==b["id"],"typed canonical stone stack")
    return e
def content(s,total):
    check(integer(s["stone_count"],total),"stone total")
    items(s["items"],total);sig=s["comparator_output"]
    check(bounded(sig,0,15) and integer(s["dust_power"],sig) and s["comparator_powered"] is (sig>0) and s["lamp_lit"] is (sig>0),"actual circuit consistency")
    return {k:s[k] for k in CONTENT.split()}
def sample(s,t,token,total,index=None):
    fields="token game_time game_time_before game_time_after controls_verified contents_rechecked target_stone_count "+CONTENT
    if index is not None:fields+=" stage_index"
    exact(s,fields,"sample schema")
    check(s["token"]==PREFIX+token and all(integer(s[k],t) for k in ("game_time","game_time_before","game_time_after")) and
          s["controls_verified"] is True and s["contents_rechecked"] is True and integer(s["target_stone_count"],total),"frozen bracket/controls")
    if index is not None:check(integer(s["stage_index"],index),"stage index")
    return content(s,total)
def freeze(s):
    exact(s,"response stable_game_time","freeze")
    check(s["response"]=="The game is frozen" and bounded(s["stable_game_time"],0,2**63-1),"freeze evidence")
    return s["stable_game_time"]
def settle(s,n):
    exact(s,"requested_ticks reported_tps reported_mspt wall_ms","settle metadata")
    check(integer(s["requested_ticks"],n) and all(type(s[k]) in (int,float) and 0<s[k]<1e9 and math.isfinite(s[k]) for k in ("reported_tps","reported_mspt","wall_ms")),"settle request")
def commands(a,b):
    prev={s["slot"]:s["count"] for s in expected_items(a)};nxt={s["slot"]:s["count"] for s in expected_items(b)};out=[]
    for slot in range(27):
        old=prev.get(slot,0);new=nxt.get(slot,0)
        if old!=new:
            cmd=f"item replace block 8 201 8 container.{slot} with "+(f"minecraft:stone {new}" if new else "minecraft:air");out.append(cmd)
    return out
def trace(t):
    exact(t,"setup initial_freeze counter_schema samples edits","timeline schema")
    setup=t["setup"];exact(setup,"preload settle clear_changed_blocks_per_slab","setup")
    clear=setup["clear_changed_blocks_per_slab"];check(type(clear) is list and len(clear)==6 and all(bounded(x,0,18432) for x in clear),"controlled clear")
    settle(setup["preload"],40);settle(setup["settle"],40)
    clock=freeze(t["initial_freeze"]);schema=t["counter_schema"];exact(schema,"name tag initial","counter tag")
    check(schema["name"]=="OutputSignal" and schema["tag"]=="int" and integer(schema["initial"],0),"actual typed output field")
    ss=t["samples"];eds=t["edits"];check(type(ss) is list and len(ss)==len(TOTALS) and type(eds) is list and len(eds)==len(TOTALS)-1,"sample/edits")
    obs=[]
    for i,(s,n) in enumerate(zip(ss,TOTALS)):
        if i:
            ed=eds[i-1];old=TOTALS[i-1]
            exact(ed,"previous_total target_total commands ordered_barrier_verified frozen_inventory_verified game_time_before game_time_after unfreeze_response settle freeze","frozen edit")
            check(integer(ed["previous_total"],old) and integer(ed["target_total"],n) and ed["commands"]==commands(old,n) and ed["ordered_barrier_verified"] is True and
                  ed["frozen_inventory_verified"] is True and integer(ed["game_time_before"],clock) and integer(ed["game_time_after"],clock) and
                  ed["unfreeze_response"]=="The game is running normally","exact authored inventory edit")
            settle(ed["settle"],40);next_clock=freeze(ed["freeze"]);check(next_clock>=clock+40,"settle elapsed");clock=next_clock
        obs.append(sample(s,clock,f"STAGE_{i}",n,i))
    sig=[x["comparator_output"] for x in obs]
    check(all(s==0 for s,n in zip(sig,TOTALS) if n==0) and any(s>0 for s,n in zip(sig,TOTALS) if n>0) and sig[4]==sig[-1],"not inert, repeated stage output")
    return obs,clock
def model(binary):
    req="CMP1\nobserve\n"+"\n".join(f"settled_total\t{n}" for n in TOTALS[1:])+"\n"
    p=subprocess.run([str(binary.resolve(strict=True))],input=req,capture_output=True,text=True,encoding="utf-8",timeout=10)
    check(p.returncode==0 and len(p.stdout.encode("utf-8"))<=65536,"native predictor")
    r=json.loads(p.stdout,object_pairs_hook=no_dups,parse_constant=invalid_constant)
    exact(r,"schema_version scope tally_parity observations","native root")
    check(integer(r["schema_version"],1) and r["scope"]==SCOPE and r["tally_parity"] is True,"native scope")
    out=r["observations"];check(type(out) is list and len(out)==len(TOTALS),"native count")
    for o,n in zip(out,TOTALS):
        exact(o,CONTENT,"native observation");content(o,n)
    return out
def desired(p,sig):
    if p in FLOORS:return {"id":"minecraft:stone","properties":{}}
    if p==CHEST:return {"id":"minecraft:chest","properties":{"facing":"north","type":"single","waterlogged":"false"}}
    if p==COMP:return {"id":"minecraft:comparator","properties":{"facing":"west","mode":"compare","powered":str(sig>0).lower()}}
    if p==DUST:return {"id":"minecraft:redstone_wire","properties":{"east":"side","north":"none","power":str(sig),"south":"none","west":"side"}}
    if p==LAMP:return {"id":"minecraft:redstone_lamp","properties":{"lit":str(sig>0).lower()}}
    return {"id":"minecraft:air","properties":{}}
def saved(run,dir,phase,final,clock):
    check(run.get("phase")==phase and run.get("reported_server_version")=="1.21.8" and run.get("ready") is True and run.get("save_flush") is True and
          integer(run.get("exit_code"),0),"official clean stop")
    if phase=="restart":
        settle(run.get("settle"),40);rt=freeze(run.get("freeze"));check(rt>=clock+40,"restart clock")
        restart=sample(run.get("restart"),rt,"RESTART",TOTALS[-1]);check(restart==final,"restart settled state")
    sig=final["comparator_output"];v=run.get("saved_state")
    exact(v,"phase target_cells_verified margin_block_cells_verified non_air block_entities_verified stone_count output_signal output_tag live_saved_exact snapshot_file sha256","saved aggregate")
    name=f"comparator-private-{phase}-x0-y192-z0.json"
    check(v["phase"]==phase and v["snapshot_file"]==name and v["live_saved_exact"] is True and v["output_tag"]=="int" and all(integer(v[k],n) for k,n in [
          ("target_cells_verified",4096),("margin_block_cells_verified",110592),("non_air",8),("block_entities_verified",2),
          ("stone_count",TOTALS[-1]),("output_signal",sig)]),"saved audit")
    s,digest=load(dir/name);check(digest==v["sha256"],"snapshot digest");check(type(s) is dict and set(s)==set(BASE+["block_entities"]),"saved section fields")
    base=validate({k:s[k] for k in BASE});check(ints(base["origin"],ORIGIN),"origin")
    for i,j in enumerate(base["states"]):
        p=[i%16,192+i//256,(i//16)%16]
        check(base["palette"][j]==desired(p,sig),"saved block state")
    be=s["block_entities"];check(type(be) is list and len(be)==2,"saved block entities")
    a,b=be;exact(a,"id position items","chest BE");exact(b,"id position signal signal_field signal_tag","comparator BE")
    check(a["id"]=="minecraft:chest" and ints(a["position"],CHEST) and items(a["items"],TOTALS[-1])==final["items"] and
          b["id"]=="minecraft:comparator" and ints(b["position"],COMP) and b["signal_field"]=="OutputSignal" and b["signal_tag"]=="int" and integer(b["signal"],sig),"saved typed inventory/signal")
    return 4096
def execute(binary,report,snapshots):
    r,_=load(report);check(type(r) is dict and integer(r.get("schema_version"),1) and r.get("fixture")=="chest-inventory-comparator" and
          r.get("scope")=="dedicated_server_no_players_no_rendering" and r.get("result_scope")=="observed_fullness_signal_no_formula_or_tick_assumption" and r.get("status")=="pass","official report")
    jar=r.get("jar");check(type(jar) is dict and jar.get("version")=="1.21.8" and jar.get("sha1")=="6bce4ef400e4efaa63a13d5e6f6b500be969ef81" and
          jar.get("sha256")=="2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7" and integer(jar.get("size_bytes"),57555044),"official pin")
    check(r.get("settings")==SETTINGS,"loopback online-mode fixture settings")
    geo=r.get("geometry");exact(geo,"origin margin_origin margin_dimensions floors chest comparator dust lamp comparator_facing comparator_mode item slot_count stack_limit target_totals settle_ticks","geometry")
    check(ints(geo["origin"],ORIGIN) and ints(geo["margin_origin"],[-16,176,-16]) and ints(geo["margin_dimensions"],[48]*3) and
          type(geo["floors"]) is list and len(geo["floors"])==4 and all(ints(a,b) for a,b in zip(geo["floors"],FLOORS)) and
          all(ints(geo[k],p) for k,p in (("chest",CHEST),("comparator",COMP),("dust",DUST),("lamp",LAMP))) and
          geo["comparator_facing"]=="west" and geo["comparator_mode"]=="compare" and geo["item"]=="minecraft:stone" and
          integer(geo["slot_count"],27) and integer(geo["stack_limit"],64) and ints(geo["target_totals"],TOTALS) and integer(geo["settle_ticks"],40),"fixture geometry")
    runs=r.get("runs");check(type(runs) is list and len(runs)==2 and all(type(x) is dict for x in runs),"official runs")
    obs,clock=trace(runs[0].get("timeline"));predicted=model(binary);mismatch=sum(a!=b for a,b in zip(obs,predicted))
    cells=sum(saved(x,snapshots,phase,obs[-1],clock) for x,phase in zip(runs,["temporal","restart"]))
    return {"schema_version":1,"status":"pass" if mismatch==0 else "rejected","scope":SCOPE,"temporal_settled_observations_compared":len(obs),
            "state_mismatches":mismatch,"tally_parity":True,"totals":TOTALS,"observed_signals":[x["comparator_output"] for x in obs],
            "predicted_signals":[x["comparator_output"] for x in predicted],"actual_restart_settled_state_verified":True,
            "actual_final_block_cells_compared":cells,"actual_saved_block_entities_verified":4,"margin_block_cells_cross_checked":221184,
            "native_pending_update_persistence_verified":False}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--model-bin",required=True,type=pathlib.Path)
    p.add_argument("--report",required=True,type=pathlib.Path);p.add_argument("--snapshots",required=True,type=pathlib.Path);a=p.parse_args()
    try:r=execute(a.model_bin,a.report,a.snapshots)
    except (Invalid,ValueError,KeyError,TypeError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","scope":SCOPE,"reason":"invalid_actual_reference_or_native_protocol"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
