#!/usr/bin/env python3
"""Actual observer scheduled block tick persistence, pinned vanilla 1.21.8.
Closed source only; authored fixture, exact frozen time, no UI/players."""
import argparse,hashlib,json,os,shutil,subprocess,sys
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import stable_time,freeze,one_tick,UNFREEZE,need,query_time
from observer_timing_fixture import observe,change,observer,WATCH,OBS,STONE
from anvil_probe import Reader,ProbeError,read_region,parse_chunk,require,id_ok
def ticks(data,cx,cz):
    """Bounded selected root block_ticks only. No raw NBT export."""
    r=Reader(data);require(r.u8()==10,"invalid_nbt_root");r.string();coords={};out=None
    for typ,name in r.compound(1):
        if name in (b"xPos",b"zPos"):
            require(typ==3 and name not in coords,"invalid_chunk_coordinates");coords[name]=r.i32()
        elif name==b"block_ticks":
            require(typ==9 and out is None,"invalid_tick_list");item=r.u8();n=r.length()
            require((item==10 or (item==0 and n==0))and n<=4096,"tick_list_bounds");out=[]
            for _ in range(n):
                values={}
                for t,k in r.compound(3):
                    require(k not in values and k in (b"i",b"p",b"t",b"x",b"y",b"z"),"invalid_tick_field")
                    if k==b"i":
                        require(t==8,"tick_id_type")
                        try:v=r.string().decode("ascii")
                        except UnicodeError:raise ProbeError("tick_id_encoding")
                        require(id_ok(v),"tick_id_format");values[k]=v
                    else:require(t==3,"tick_int_type");values[k]=r.i32()
                require(set(values)=={b"i",b"p",b"t",b"x",b"y",b"z"},"tick_fields_missing")
                require(values[b"x"]//16==cx and values[b"z"]//16==cz,"tick_wrong_chunk")
                out.append((values[b"i"],values[b"x"],values[b"y"],values[b"z"],values[b"p"],values[b"t"]))
        else:r.skip(typ,2)
    require(r.pos==len(r.data) and coords=={b"xPos":cx,b"zPos":cz} and out is not None,"tick_root_invalid")
    require(len({x[:4] for x in out})==len(out),"duplicate_tick")
    return out
def target_state(path):
    data=read_region(path,0,0);parts=parse_chunk(data,0,0);section=parts.get(12)
    need(section is not None,"missing target section")
    def get(p):
        x,y,z=p;i=(y%16)*256+(z%16)*16+x%16;row=section.entries[section.index_at(i)]
        return row["id"],row["properties"]
    return (get(OBS),get(WATCH),ticks(data,0,0))
def run(a,r):
    work,argv=prepare(a,r,None);r["runs"]=[]
    # Actual timed mutation followed by frozen save/stop before the due pulse.
    phase={"phase":"pending"};r["runs"].append(phase);c=Console(argv,work,"pending")
    try:
        phase.update(c.ready(a.ready_timeout));c.send("forceload add -16 -16 31 31");sprint(c,40,a.command_timeout)
        for y in range(176,224,8):c.send(f"fill -16 {y} -16 31 {y+7} 31 minecraft:air")
        c.send("setblock 8 200 8 "+observer(False));sprint(c,40,a.command_timeout)
        now=freeze(c,a.command_timeout)["stable_game_time"];initial=observe(c,"MCHEADLESS_PENDING_INITIAL",now,False,a.command_timeout)
        need(not initial["powered"],"observer not initially idle")
        change(c,True,now,a.command_timeout)
        after0=observe(c,"MCHEADLESS_PENDING_0",now,True,a.command_timeout);need(not after0["powered"],"pulse already on")
        now=one_tick(c,now,a.command_timeout)["after_game_time"];after1=observe(c,"MCHEADLESS_PENDING_1",now,True,a.command_timeout)
        need(not after1["powered"],"pulse not pending after one tick");phase["observations"]=[initial,after0,after1]
        c.send("save-all flush");c.wait(INFO+r"Saved the game\s*$",a.command_timeout,"pending save")
        need(stable_time(c,a.command_timeout,now)==now,"save moved frozen clock");phase["frozen_save_game_time"]=now
        phase["exit_code"]=c.stop(a.command_timeout)
    finally:c.cleanup()
    path=work/"smoke-world"/"region"/"r.0.0.mca"
    # Preserve one closed region privately before restart; source is an
    # authored disposable fixture. Nothing raw is committed or exported.
    checkpoint=work/"pending-closed";checkpoint.mkdir(mode=0o700)
    saved=checkpoint/"r.0.0.mca";shutil.copyfile(path,saved);os.chmod(saved,0o600)
    obs,watch,records=target_state(saved)
    need(obs==("minecraft:observer",{"facing":"east","powered":"false"})and watch==(STONE,{}),"pending closed state differs")
    target=[x for x in records if x[1:4]==OBS]
    need(len(target)==1 and target[0][0]=="minecraft:observer","missing exact pending observer block tick")
    phase["closed"]={"observer_pending":True,"target_block_ticks":len(target),"priority":target[0][4],"relative_delay":target[0][5],"total_chunk_block_ticks":len(records)}
    # Restart may already advance ticks before first ready/freeze; record
    # observed clock/state, not a fabricated exact resumed timing sequence.
    second={"phase":"restart"};r["runs"].append(second);c=Console(argv,work,"restart")
    try:
        second.update(c.ready(a.ready_timeout));c.send("forceload add -16 -16 31 31")
        observed=freeze(c,a.command_timeout)["stable_game_time"];second["first_frozen_observation"]=observe(c,"MCHEADLESS_PENDING_RESTART",observed,True,a.command_timeout)
        c.send("tick unfreeze");c.wait(UNFREEZE,a.command_timeout,"pending unfreeze");sprint(c,20,a.command_timeout)
        c.send(state_predicate([(WATCH,STONE),(OBS,observer(False))],"MCHEADLESS_PENDING_FINAL"));c.wait(marker("MCHEADLESS_PENDING_FINAL"),a.command_timeout,"pending final")
        c.send("save-all flush");c.wait(INFO+r"Saved the game\s*$",a.command_timeout,"pending restart save");second["exit_code"]=c.stop(a.command_timeout)
    finally:c.cleanup()
    obs,watch,records=target_state(path)
    need(obs==("minecraft:observer",{"facing":"east","powered":"false"})and watch==(STONE,{}),"final closed state differs")
    need(not any(x[1:4]==OBS for x in records),"pending observer not cleared by settle")
    second["closed"]={"observer_pending":False,"target_block_ticks":0,"total_chunk_block_ticks":len(records)}
    r["status"]="pass"
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--jar",type=Path,required=True);p.add_argument("--work-dir",type=Path,required=True);p.add_argument("--java",default="java");p.add_argument("--expected-sha1",default=OFFICIAL_SHA1);p.add_argument("--accept-eula",action="store_true");p.add_argument("--ready-timeout",type=bounded_int(1,600),default=180);p.add_argument("--command-timeout",type=bounded_int(1,180),default=30);p.add_argument("--heap-mib",type=bounded_int(512,4096),default=1024)
    a=p.parse_args();r={"schema_version":1,"status":"failed","scope":"dedicated_server_no_players_no_rendering","fixture":"observer_pending_block_tick"}
    try:run(a,r)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError) as e:r["error"]=str(e)[:1000]
    except KeyboardInterrupt:r["error"]="interrupted"
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r["status"]=="pass"else 1
if __name__=="__main__":raise SystemExit(main())
