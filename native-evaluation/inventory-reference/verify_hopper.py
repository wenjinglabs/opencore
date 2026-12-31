#!/usr/bin/env python3
"""Compare actual frozen single-hopper transfer/cooldown trace and saved state."""
import argparse, hashlib, json, math, pathlib, subprocess, sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"mc-headless"/"rust-adapter"))
from adapter import validate, Invalid, check, no_dups
ORIGIN=[0,192,0];HOP=[8,201,8];CHEST=[9,201,8]
FLOORS=[[8,200,8],[9,200,8]]
HP={"enabled":"true","facing":"east"}
CP={"facing":"north","type":"single","waterlogged":"false"}
BASE="schema_version origin dimensions order palette states properties_preserved".split()
TRANSFERS=[1,9,17,25]
def invalid_constant(_):raise Invalid("nonfinite")
def load(path):
    with path.open("rb") as f:raw=f.read(2*1024*1024+1)
    check(0<len(raw)<=2*1024*1024,"input length")
    return json.loads(raw,object_pairs_hook=no_dups,parse_constant=invalid_constant),hashlib.sha256(raw).hexdigest()
def exact(o,keys,label):check(type(o) is dict and set(o)==set(keys.split()),label)
def integer(v,n):return type(v) is int and v==n
def ints(v,e):return type(v) is list and len(v)==len(e) and all(integer(a,b) for a,b in zip(v,e))
def items(v,n):
    # Observed fixture contains only plain stone stack in slot 0, no extra
    # item components, alternative IDs, split stacks or unobserved slots.
    check(type(n) is int and 0<=n<=4 and type(v) is list,"stack count/list")
    if n==0:check(v==[],"empty inventory");return []
    check(len(v)==1,"single observed stack")
    x=v[0];exact(x,"slot id count","stack fields")
    check(integer(x["slot"],0) and x["id"]=="minecraft:stone" and integer(x["count"],n),"typed observed stack")
    return [{"slot":0,"id":"minecraft:stone","count":n}]
def content(s,initial=False):
    h=s["hopper_count"];c=s["chest_count"];cd=s["transfer_cooldown"]
    hi=items(s["hopper_items"],h);ci=items(s["chest_items"],c)
    check(h+c==(0 if initial else 4) and type(cd) is int and 0<=cd<=8,"conservation/cooldown")
    return {"hopper_count":h,"chest_count":c,"hopper_items":hi,"chest_items":ci,"transfer_cooldown":cd}
def sample(s,t,token,offset=None):
    fields="game_time game_time_before game_time_after token contents_rechecked controls_verified hopper_count chest_count hopper_items chest_items transfer_cooldown"
    if offset is not None:fields+=" offset_ticks"
    if offset is not None and offset>0:fields+=" step"
    exact(s,fields,"sample schema")
    check(s["token"]==token and all(integer(s[k],t) for k in ("game_time","game_time_before","game_time_after")) and
          s["contents_rechecked"] is True and s["controls_verified"] is True,"frozen bracket/controls")
    if offset is not None:check(integer(s["offset_ticks"],offset),"offset")
    if offset is not None and offset>0:
        st=s["step"];exact(st,"request response before_game_time after_game_time stable_game_time","step schema")
        check(st["request"]=="tick step 1t" and st["response"]=="Stepping 1 tick(s)" and
              integer(st["before_game_time"],t-1) and integer(st["after_game_time"],t) and integer(st["stable_game_time"],t),"one tick/refreeze")
    return {"game_time":t,**content(s,initial=offset is None)}
def settle_meta(s,requested):
    exact(s,"requested_ticks reported_tps reported_mspt wall_ms","settle metadata")
    check(integer(s["requested_ticks"],requested) and all(type(s[k]) in (int,float) and 0<s[k]<1e9 and math.isfinite(s[k])
          for k in ("reported_tps","reported_mspt","wall_ms")),"settle request")
def final_predicate(s):
    exact(s,"hopper_count chest_count hopper_items chest_items controls_verified transfer_cooldown","final predicate")
    check(s["controls_verified"] is True,"final controls")
    v=content(s)
    check(v["hopper_count"]==0 and v["chest_count"]==4 and v["transfer_cooldown"]==0,"settled inventory")
    return v
def trace(t):
    exact(t,"setup freeze initial insertion samples observed_transfer_offsets_ticks first_drained_offset_ticks unfreeze_response post_unfreeze_settle final_predicate","timeline")
    f=t["freeze"];exact(f,"response stable_game_time","freeze")
    start=f["stable_game_time"];check(type(start) is int and 0<=start<=2**64-48 and f["response"]=="The game is frozen","freeze")
    initial=sample(t["initial"],start,"MCHEADLESS_HOPPER_INITIAL");check(initial["transfer_cooldown"]==0,"initial cooldown")
    ins=t["insertion"];exact(ins,"request ordered_barrier_verified game_time_before game_time_after","insertion")
    check(ins["request"]=="item replace block 8 201 8 container.0 with minecraft:stone 4" and
          ins["ordered_barrier_verified"] is True and integer(ins["game_time_before"],start) and integer(ins["game_time_after"],start),"frozen insertion")
    ss=t["samples"];check(type(ss) is list and len(ss)==28,"sample coverage")
    obs=[initial];actions=["observe"]
    for i,s in enumerate(ss):
        obs.append(sample(s,start+i,f"MCHEADLESS_HOPPER_STEP_{i}",i));actions.append("insert_four" if i==0 else "step")
    check(obs[1]["hopper_count"]==4 and obs[1]["chest_count"]==0 and obs[1]["transfer_cooldown"]==0,"post insertion")
    transfers=[]
    for i in range(1,28):
        delta=obs[i+1]["chest_count"]-obs[i]["chest_count"]
        check(delta in (0,1),"unexpected transfer amount")
        if delta:transfers.append(i)
    drained=next((i for i in range(28) if obs[i+1]["hopper_count"]==0),None)
    check(transfers==TRANSFERS and ints(t["observed_transfer_offsets_ticks"],TRANSFERS) and drained==25 and
          integer(t["first_drained_offset_ticks"],25),"observed transfer/drain coverage")
    check(t["unfreeze_response"]=="The game is running normally","unfreeze")
    settle_meta(t["post_unfreeze_settle"],20);final=final_predicate(t["final_predicate"])
    return start,actions,obs,final
def model(binary,start,actions):
    request=f"HOP1\t{start}\n"+"\n".join(actions)+"\n"
    p=subprocess.run([str(binary.resolve(strict=True))],input=request,capture_output=True,text=True,encoding="utf-8",timeout=10)
    check(p.returncode==0 and len(p.stdout.encode("utf-8"))<=65536,"native predictor")
    r=json.loads(p.stdout,object_pairs_hook=no_dups,parse_constant=invalid_constant)
    exact(r,"schema_version scope layout_parity observations","native root")
    check(integer(r["schema_version"],1) and r["scope"]=="isolated_hopper_to_chest_observed_subset" and r["layout_parity"] is True,"native scope")
    out=r["observations"];check(type(out) is list and len(out)==len(actions),"native count")
    for i,o in enumerate(out):
        exact(o,"game_time transfer_cooldown hopper_count chest_count hopper_items chest_items","native observation")
        check(type(o["game_time"]) is int,"native clock");content(o,initial=i==0)
    return out
def saved(run,dir,phase):
    check(run.get("phase")==phase and run.get("reported_server_version")=="1.21.8" and run.get("ready") is True and
          run.get("save_flush") is True and integer(run.get("exit_code"),0),"official clean stop")
    if phase=="restart":settle_meta(run.get("settle"),20);final_predicate(run.get("restart_predicate"))
    v=run.get("saved_state")
    exact(v,"phase block_entities_verified chest_count hopper_count margin_block_cells_verified non_air sha256 snapshot_file target_cells_verified transfer_cooldown","saved aggregate")
    name=f"hopper-private-{phase}-x0-y192-z0.json"
    check(v["phase"]==phase and v["snapshot_file"]==name and all(integer(v[k],e) for k,e in [
          ("block_entities_verified",2),("chest_count",4),("hopper_count",0),("margin_block_cells_verified",110592),
          ("non_air",4),("target_cells_verified",4096),("transfer_cooldown",0)]),"saved state/margin")
    s,digest=load(dir/name);check(digest==v["sha256"],"snapshot digest");check(type(s) is dict and set(s)==set(BASE+["block_entities"]),"saved section keys")
    base=validate({k:s[k] for k in BASE});check(base["origin"]==ORIGIN,"target origin")
    for i,j in enumerate(base["states"]):
        p=[i%16,192+i//256,(i//16)%16];e={"id":"minecraft:air","properties":{}}
        if p in FLOORS:e={"id":"minecraft:stone","properties":{}}
        if p==HOP:e={"id":"minecraft:hopper","properties":HP}
        if p==CHEST:e={"id":"minecraft:chest","properties":CP}
        check(base["palette"][j]==e,"saved block mismatch")
    be=s["block_entities"];check(type(be) is list and len(be)==2,"saved typed block entities")
    h,c=be;exact(h,"id position items transfer_cooldown","hopper block entity");exact(c,"id position items transfer_cooldown","chest block entity")
    check(h["id"]=="minecraft:hopper" and ints(h["position"],HOP) and integer(h["transfer_cooldown"],0) and
          c["id"]=="minecraft:chest" and ints(c["position"],CHEST) and c["transfer_cooldown"] is None,"saved typed identities/cooldown")
    items(h["items"],0);items(c["items"],4)
    return 4096
def execute(binary,report,snapshots):
    r,_=load(report);check(type(r) is dict and integer(r.get("schema_version"),1) and r.get("fixture")=="hopper-chest-temporal" and
          r.get("scope")=="dedicated_server_no_players_no_rendering" and r.get("status")=="pass","official report")
    jar=r.get("jar");check(type(jar) is dict and jar.get("version")=="1.21.8" and jar.get("sha1")=="6bce4ef400e4efaa63a13d5e6f6b500be969ef81" and integer(jar.get("size_bytes"),57555044),"official jar pin")
    geo=r.get("geometry");exact(geo,"chest chest_properties floors hopper hopper_properties insert_count insert_item margin_dimensions margin_origin origin","geometry")
    check(ints(geo["chest"],CHEST) and ints(geo["hopper"],HOP) and geo["chest_properties"]==CP and geo["hopper_properties"]==HP and
          type(geo["floors"]) is list and len(geo["floors"])==2 and all(ints(a,b) for a,b in zip(geo["floors"],FLOORS)) and
          integer(geo["insert_count"],4) and geo["insert_item"]=="minecraft:stone" and ints(geo["margin_dimensions"],[48,48,48]) and
          ints(geo["margin_origin"],[-16,176,-16]) and ints(geo["origin"],ORIGIN),"fixture geometry")
    runs=r.get("runs");check(type(runs) is list and len(runs)==2 and all(type(v) is dict for v in runs),"official runs")
    start,actions,observed,final=trace(runs[0].get("timeline"))
    # Extra 20 native steps compare the stable result only, not unobserved
    # intermediate actual tick behavior after the server was unfrozen.
    predicted=model(binary,start,actions+["step"]*20)
    mismatch=sum(a!=b for a,b in zip(observed,predicted[:len(observed)]))
    final_match=content(predicted[-1])==final
    saved_cells=sum(saved(x,snapshots,phase) for x,phase in zip(runs,["temporal","restart"]))
    return {"schema_version":1,"status":"pass" if mismatch==0 and final_match else "rejected",
            "scope":"isolated_single_enabled_hopper_to_chest_temporal_subset","observations_compared":len(observed),
            "state_mismatches":mismatch,"layout_parity":True,"initial_game_time":start,"last_observed_game_time":observed[-1]["game_time"],
            "transfer_offsets_ticks":TRANSFERS,"drain_offset_ticks":25,"settled_final_state_match":final_match,
            "actual_final_block_cells_compared":saved_cells,"actual_saved_block_entities_verified":4,"margin_block_cells_cross_checked":221184,
            "native_pending_cooldown_persistence_verified":False}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--model-bin",required=True,type=pathlib.Path)
    p.add_argument("--report",required=True,type=pathlib.Path);p.add_argument("--snapshots",required=True,type=pathlib.Path);a=p.parse_args()
    try:r=execute(a.model_bin,a.report,a.snapshots)
    except (Invalid,ValueError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","scope":"isolated_single_enabled_hopper_to_chest_temporal_subset","reason":"invalid_actual_reference_or_native_protocol"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
