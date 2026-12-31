#!/usr/bin/env python3
"""Compare original bounded flat-grid model to observed actual obstacle fixture."""
import argparse,hashlib,json,math,pathlib,subprocess,sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"mc-headless"/"rust-adapter"))
from adapter import validate,Invalid,check,no_dups
SCOPE="single_source_flat_bounded_water_grid"
BASE="schema_version origin dimensions order palette states properties_preserved".split()
ORIGIN=[0,192,0];SOURCE=(2,201,8);BLOCKER=(5,201,8)
CHANNEL=[(x,201,8) for x in range(2,11)]+[(x,201,z) for z in (7,9) for x in range(4,7)]
FLOOR={(x,200,z) for x in range(1,12) for z in range(6,11)}
TOP={(x,201,z) for x in range(1,12) for z in range(6,11)}
PERMANENT=FLOOR|(TOP-set(CHANNEL))
PHASES=["blocked","open","removed","restart_removed"]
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
def settle(s,n):
    exact(s,"requested_ticks reported_tps reported_mspt wall_ms","settle metadata")
    check(integer(s["requested_ticks"],n) and all(type(s[k]) in (int,float) and 0<s[k]<1e9 and math.isfinite(s[k]) for k in ("reported_tps","reported_mspt","wall_ms")),"settle request")
def levels(v,phase):
    check(type(v) is list and len(v)==len(CHANNEL),"cell level count")
    for p,x in zip(CHANNEL,v):
        if phase=="blocked" and p==BLOCKER:check(x=="stone","initial blocker")
        elif phase in ("removed","restart_removed"):check(x is None,"drained")
        elif p==SOURCE:check(integer(x,0),"single source")
        else:check(x is None or bounded(x,1,7),"flat flowing level/no regeneration")
    return v
def setup(s):
    exact(s,"clear_changed_blocks_per_slab floor_blocks_placed top_blocks_placed channel_open_cells","setup")
    a=s["clear_changed_blocks_per_slab"];check(type(a) is list and len(a)==6 and all(bounded(n,0,18432) for n in a) and
          integer(s["floor_blocks_placed"],55) and integer(s["top_blocks_placed"],55) and integer(s["channel_open_cells"],14),"fixed geometry construction")
def desired(p,phase,vs):
    if p in PERMANENT:return {"id":"minecraft:stone","properties":{}}
    if p in CHANNEL:
        n=vs[CHANNEL.index(p)]
        if n=="stone":return {"id":"minecraft:stone","properties":{}}
        if type(n) is int:return {"id":"minecraft:water","properties":{"level":str(n)}}
    return {"id":"minecraft:air","properties":{}}
def saved(run,dir,phase,prior):
    check(run.get("phase")==phase and run.get("reported_server_version")=="1.21.8" and run.get("ready") is True and run.get("save_flush") is True and
          integer(run.get("exit_code"),0),"official clean stop")
    settle(run.get("preload_settle"),40);settle(run.get("settle"),240)
    if phase=="blocked":setup(run.get("setup"))
    else:
        check(run.get("preceding_state_verified") is True and levels(run.get("preceding_live_levels"),prior[0])==prior[1],"preceding closed state")
    live=levels(run.get("live_levels"),phase)
    s=run.get("saved_state");exact(s,"phase observed_levels margin_block_cells_verified target_cells_verified stone_count source_cells flowing_cells falling_levels live_saved_exact snapshot_file sha256","saved summary")
    name=f"water-obstacle-private-{phase}-x0-y192-z0.json"
    check(s["phase"]==phase and s["snapshot_file"]==name and s["live_saved_exact"] is True and levels(s["observed_levels"],phase)==live and
          all(integer(s[k],n) for k,n in [("target_cells_verified",4096),("margin_block_cells_verified",110592),
              ("stone_count",95+int(phase=="blocked")),("source_cells",sum(integer(x,0) for x in live)),("flowing_cells",sum(bounded(x,1,7) for x in live)),("falling_levels",0)]),"saved live parity/counts")
    snap,digest=load(dir/name);check(digest==s["sha256"],"snapshot digest")
    snap=validate(snap);check(ints(snap["origin"],ORIGIN),"section origin")
    for i,j in enumerate(snap["states"]):
        p=(i%16,192+i//256,(i//16)%16)
        check(snap["palette"][j]==desired(p,phase,live),"exact closed block state")
    return live
def model(binary):
    walls=["".join("." if (x,201,z) in CHANNEL and (x,201,z)!=BLOCKER else "#" for x in range(1,12)) for z in range(6,11)]
    req="WGRID1\t11\t5\n"+"\n".join(walls)+"\nsource\t1\t2\nopen\t4\t2\nremove_source\nobserve\n"
    p=subprocess.run([str(binary.resolve(strict=True))],input=req,capture_output=True,text=True,encoding="utf-8",timeout=10)
    check(p.returncode==0 and len(p.stdout.encode("utf-8"))<=65536,"native predictor")
    r=json.loads(p.stdout,object_pairs_hook=no_dups,parse_constant=invalid_constant)
    exact(r,"schema_version scope full_sparse_parity width height observations","native root")
    check(integer(r["schema_version"],1) and r["scope"]==SCOPE and r["full_sparse_parity"] is True and
          integer(r["width"],11) and integer(r["height"],5),"native scope/dimensions")
    obs=r["observations"];check(type(obs) is list and len(obs)==4,"native count")
    out=[]
    for phase,row in zip(PHASES,obs):
        check(type(row) is str and len(row)==55 and all(x in "#.01234567" for x in row),"native grid")
        ls=[]
        for z in range(6,11):
            for x in range(1,12):
                p=(x,201,z);ch=row[(z-6)*11+x-1]
                if p not in CHANNEL:check(ch=="#","native permanent wall")
        for x,y,z in CHANNEL:
            c=row[(z-6)*11+x-1];ls.append(None if c=="." else "stone" if c=="#" else int(c))
        out.append(levels(ls,phase))
    return out
def execute(binary,report,snapshots):
    r,_=load(report);check(type(r) is dict and integer(r.get("schema_version"),1) and r.get("fixture")=="water-obstacle-branch" and
          r.get("scope")=="dedicated_server_no_players_no_rendering" and r.get("result_scope")=="observed_water_levels_only_no_shortest_path_assumption" and r.get("status")=="pass","official report")
    jar=r.get("jar");check(type(jar) is dict and jar.get("version")=="1.21.8" and jar.get("sha1")=="6bce4ef400e4efaa63a13d5e6f6b500be969ef81" and
          jar.get("sha256")=="2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7" and integer(jar.get("size_bytes"),57555044),"official pin")
    check(r.get("settings")==SETTINGS,"loopback online-mode fixture settings")
    geo=r.get("geometry");exact(geo,"origin margin_origin margin_dimensions floor_rectangle top_rectangle channel_positions source blocker permanent_stone_count settle_ticks","geometry")
    check(ints(geo["origin"],ORIGIN) and ints(geo["margin_origin"],[-16,176,-16]) and ints(geo["margin_dimensions"],[48]*3) and ints(geo["floor_rectangle"],[1,200,6,11,200,10]) and
          ints(geo["top_rectangle"],[1,201,6,11,201,10]) and type(geo["channel_positions"]) is list and len(geo["channel_positions"])==15 and all(ints(x,p) for x,p in zip(geo["channel_positions"],CHANNEL)) and
          ints(geo["source"],SOURCE) and ints(geo["blocker"],BLOCKER) and integer(geo["permanent_stone_count"],95) and integer(geo["settle_ticks"],240),"fixed geometry")
    runs=r.get("runs");check(type(runs) is list and len(runs)==4 and all(type(x) is dict for x in runs),"official runs")
    prev=None;observed=[]
    for run,phase in zip(runs,PHASES):
        lv=saved(run,snapshots,phase,prev);observed.append(lv);prev=(phase,lv)
    predicted=model(binary);mismatches=[sum(x!=y for x,y in zip(a,b)) for a,b in zip(observed,predicted)]
    return {"schema_version":1,"status":"pass" if not any(mismatches) else "rejected","scope":SCOPE,"actual_phase_count":4,
            "channel_cells_compared":60,"level_mismatches":sum(mismatches),"full_sparse_parity":True,"phase_level_mismatches":dict(zip(PHASES,mismatches)),
            "observed_levels":dict(zip(PHASES,observed)), "predicted_levels":dict(zip(PHASES,predicted)),
            "actual_live_saved_state_verified":True,"actual_final_block_cells_compared":16384,
            "margin_block_cells_cross_checked":442368,"native_pending_fluid_persistence_verified":False}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--model-bin",required=True,type=pathlib.Path)
    p.add_argument("--report",required=True,type=pathlib.Path);p.add_argument("--snapshots",required=True,type=pathlib.Path);a=p.parse_args()
    try:r=execute(a.model_bin,a.report,a.snapshots)
    except (Invalid,ValueError,KeyError,TypeError,OSError,UnicodeError,subprocess.SubprocessError,RecursionError):
        r={"schema_version":1,"status":"rejected","scope":SCOPE,"reason":"invalid_actual_reference_or_native_protocol"}
    print(json.dumps(r,ensure_ascii=True,sort_keys=True));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
