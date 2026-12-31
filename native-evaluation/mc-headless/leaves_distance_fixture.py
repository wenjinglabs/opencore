#!/usr/bin/env python3
"""Pinned vanilla 1.21.8 headless persistent leaf distance propagation across a chunk seam.
No random decay, player, client, assets or simulation claims beyond this fixture.
"""
import argparse,json,re,subprocess
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import stable_time,freeze,one_tick,UNFREEZE,need,query_time
from repeater_lock_fixture import choose
from anvil_probe import ProbeError,read_region,parse_chunk
LOG=(10,201,8);LEAVES=tuple((x,201,8) for x in range(11,18))
AIR="minecraft:air";WOOD="minecraft:oak_log[axis=y]"
def leaf(d):
    return f"minecraft:oak_leaves[distance={d},persistent=true,waterlogged=false]"
def observe(c,tag,tick,log_on,timeout):
    need(query_time(c,timeout)==tick,"leaf observation start not frozen")
    c.send(state_predicate([(LOG,WOOD if log_on else AIR)],tag+"_LOG_OK"))
    c.wait(marker(tag+"_LOG_OK"),timeout,"leaf log exact")
    distances=[]
    for i,pos in enumerate(LEAVES):
        val=choose(c,tag+"_L"+str(i),[(pos,leaf(d)) for d in range(1,8)],timeout)
        distances.append(val+1)
    need(query_time(c,timeout)==tick,"leaf observation moved clock")
    return {"game_time":tick,"log_on":log_on,"distances":distances}
def mutate(c,on,tick,timeout):
    need(stable_time(c,timeout,tick)==tick,"leaf mutation not frozen")
    c.send("setblock 10 201 8 "+(WOOD if on else AIR))
    c.wait(re.compile(INFO+r"Changed the block at 10, 201, 8\.?\s*$"),timeout,"leaf log edit")
    need(query_time(c,timeout)==tick,"leaf edit moved clock")
def final_audit(work):
    region=work/"smoke-world"/"region"
    expected={p:("minecraft:oak_leaves",{"distance":"7","persistent":"true","waterlogged":"false"})for p in LEAVES}
    cells=nonair=0
    for cz in range(-1,2):
        for cx in range(-1,2):
            parts=parse_chunk(read_region(region/f"r.{cx//32}.{cz//32}.mca",cx,cz),cx,cz)
            for sy in range(11,14):
                d=parts.get(sy);need(d is not None,"missing leaf fixture section")
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16)
                    row=d.entries[d.index_at(i)];want=expected.get(p,(AIR,{}))
                    need((row["id"],row["properties"])==want,"leaf controlled margin differs")
                    nonair+=want[0]!=AIR;cells+=1
    need((cells,nonair)==(110592,7),"leaf audit incomplete")
    return {"cells":cells,"non_air":nonair,"distance_all_7":True}
def run(a,r):
    work,argv=prepare(a,r,None);r["runs"]=[]
    for phase in ("temporal","restart"):
        row={"phase":phase};r["runs"].append(row);c=Console(argv,work,phase)
        try:
            row.update(c.ready(a.ready_timeout));c.send("forceload add -16 -16 31 31");sprint(c,40,a.command_timeout)
            if phase=="temporal":
                c.send("gamerule randomTickSpeed 0")
                c.wait(INFO+r"Gamerule randomTickSpeed is now set to: 0\s*$",a.command_timeout,"leaf random ticks disabled")
                for y in range(176,224,8):c.send(f"fill -16 {y} -16 31 {y+7} 31 "+AIR)
                for x,y,z in LEAVES:c.send(f"setblock {x} {y} {z} "+leaf(7))
                sprint(c,40,a.command_timeout)
                t=freeze(c,a.command_timeout)["stable_game_time"]
                init=observe(c,"MCHEADLESS_LEAF_INITIAL",t,False,a.command_timeout);need(init["distances"]==[7]*7,"leaf initial not settled");row["initial"]=init
                phases=[]
                for name,on,length,end in (("add",True,10,[1,2,3,4,5,6,7]),("remove",False,20,[7]*7)):
                    samples=[];mutate(c,on,t,a.command_timeout)
                    for offset in range(length):
                        if offset:t=one_tick(c,t,a.command_timeout)["after_game_time"]
                        shot=observe(c,f"MCHEADLESS_LEAF_{name}_{offset}",t,on,a.command_timeout);shot["offset"]=offset;samples.append(shot)
                    need(samples[-1]["distances"]==end,"leaf distance final mismatch")
                    phases.append({"name":name,"samples":samples})
                row["phases"]=phases
                c.send("tick unfreeze");c.wait(UNFREEZE,a.command_timeout,"leaf unfreeze");sprint(c,20,a.command_timeout)
            c.send(state_predicate([(LOG,AIR)]+[(p,leaf(7)) for p in LEAVES],"MCHEADLESS_LEAF_FINAL"))
            c.wait(marker("MCHEADLESS_LEAF_FINAL"),a.command_timeout,"leaf final")
            c.send("save-all flush");c.wait(INFO+r"Saved the game\s*$",a.command_timeout,"leaf save");row["exit_code"]=c.stop(a.command_timeout)
        finally:c.cleanup()
        row["closed"]=final_audit(work)
    r["status"]="pass"
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--jar",type=Path,required=True);p.add_argument("--work-dir",type=Path,required=True);p.add_argument("--java",default="java");p.add_argument("--expected-sha1",default=OFFICIAL_SHA1);p.add_argument("--accept-eula",action="store_true");p.add_argument("--ready-timeout",type=bounded_int(1,600),default=180);p.add_argument("--command-timeout",type=bounded_int(1,180),default=30);p.add_argument("--heap-mib",type=bounded_int(512,4096),default=1024)
    a=p.parse_args();r={"schema_version":1,"status":"failed","scope":"dedicated_server_no_players_no_rendering","fixture":"persistent_leaf_distance"}
    try:run(a,r)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError)as e:r["error"]=str(e)[:1000]
    except KeyboardInterrupt:r["error"]="interrupted"
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r["status"]=="pass"else 1
if __name__=="__main__":raise SystemExit(main())
