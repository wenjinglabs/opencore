#!/usr/bin/env python3
"""Pinned 1.21.8 iron door pair across vertical section seam.
Strict block placement initializes an authored pair; actual regular adjacent
redstone mutation, exact complementary lower/upper state, no player/rendering.
"""
import argparse,json,re,subprocess
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import freeze,stable_time,one_tick,UNFREEZE,need,query_time
from repeater_lock_fixture import choose
from anvil_probe import ProbeError,read_region,parse_chunk
AIR="minecraft:air";STONE="minecraft:stone";POWER="minecraft:redstone_block"
# Lower at y207 and upper y208, across two 16³ sections. One power
# source adjacent to each lower/upper half, separate doors and configurations.
DOORS=((4,"north","left",207),(12,"east","right",208))
def door(half,facing,hinge,opened,powered):
    return f"minecraft:iron_door[half={half},facing={facing},hinge={hinge},open={'true' if opened else 'false'},powered={'true' if powered else 'false'}]"
def input_states(on):
    return [((9,y,z),POWER if on else AIR)for z,_,_,y in DOORS]
def observe(c,tag,tick,on,timeout):
    need(query_time(c,timeout)==tick,"door observation not frozen")
    c.send(state_predicate(input_states(on),tag+"_INPUT"))
    c.wait(marker(tag+"_INPUT"),timeout,"exact door power input")
    states=[]
    for i,(z,f,h,_) in enumerate(DOORS):
        halves=[]
        for half,y in (("lower",207),("upper",208)):
            choices=[((8,y,z),door(half,f,h,o,p))for o in (False,True)for p in (False,True)]
            v=choose(c,tag+"_D"+str(i)+"_"+half,choices,timeout)
            halves.append({"open":v>=2,"powered":v%2==1})
        states.append(halves)
    need(query_time(c,timeout)==tick,"door observation moved clock")
    return {"game_time":tick,"input":on,"doors":states}
def change(c,on,t,timeout):
    need(stable_time(c,timeout,t)==t,"door mutation not frozen")
    for z,_,_,y in DOORS:
        c.send(f"setblock 9 {y} {z} "+(POWER if on else AIR))
        c.wait(re.compile(INFO+rf"Changed the block at 9, {y}, {z}\.?\s*$"),timeout,"door input edit")
    need(query_time(c,timeout)==t,"door mutation moved clock")
def expected(on,include_power=False):
    rows=[]
    for z,f,h,y in DOORS:
        rows.append(((8,206,z),STONE))
        for half,yy in (("lower",207),("upper",208)):rows.append(((8,yy,z),door(half,f,h,on,on)))
        if include_power:rows.append(((9,y,z),POWER if on else AIR))
    return rows
def audit(work):
    want={}
    for z,f,h,_ in DOORS:
        want[(8,206,z)]=(STONE,{})
        for half,y in (("lower",207),("upper",208)):
            want[(8,y,z)]=("minecraft:iron_door",{"facing":f,"half":half,"hinge":h,"open":"false","powered":"false"})
    region=work/"smoke-world"/"region";cells=nonair=0
    for cz in range(-1,2):
        for cx in range(-1,2):
            chunk=parse_chunk(read_region(region/f"r.{cx//32}.{cz//32}.mca",cx,cz),cx,cz)
            for sy in range(11,14):
                d=chunk.get(sy);need(d is not None,"door margin section absent")
                for i in range(4096):
                    pos=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16);row=d.entries[d.index_at(i)];state=want.get(pos,(AIR,{}))
                    need((row["id"],row["properties"])==state,"door margin differs")
                    cells+=1;nonair+=state[0]!=AIR
    need(cells==110592 and nonair==6,"door audit incomplete")
    return {"cells":cells,"non_air":nonair,"pairs":2,"all_closed_unpowered":True}
def run(a,r):
    work,argv=prepare(a,r,None);r["runs"]=[]
    for phase in ("temporal","restart"):
        stage={"phase":phase};r["runs"].append(stage);c=Console(argv,work,phase)
        try:
            stage.update(c.ready(a.ready_timeout));c.send("forceload add -16 -16 31 31");sprint(c,40,a.command_timeout)
            if phase=="temporal":
                c.send("gamerule randomTickSpeed 0");c.wait(INFO+r"Gamerule randomTickSpeed is now set to: 0\s*$",a.command_timeout,"random ticks disabled")
                for y in range(176,224,8):c.send(f"fill -16 {y} -16 31 {y+7} 31 "+AIR)
                for z,f,h,_ in DOORS:
                    c.send(f"setblock 8 206 {z} "+STONE)
                    for half,y in (("lower",207),("upper",208)):
                        c.send(f"setblock 8 {y} {z} "+door(half,f,h,False,False)+" strict")
                        c.wait(re.compile(INFO+rf"Changed the block at 8, {y}, {z}\.?\s*$"),a.command_timeout,"strict authored door half")
                sprint(c,40,a.command_timeout);t=freeze(c,a.command_timeout)["stable_game_time"]
                init=observe(c,"MCHEADLESS_DOOR_INITIAL",t,False,a.command_timeout);need(all(not x["open"]and not x["powered"]for pair in init["doors"]for x in pair),"door not initially closed")
                stage["initial"]=init;phases=[]
                for name,on in (("power",True),("remove",False)):
                    change(c,on,t,a.command_timeout);rows=[]
                    for off in range(4):
                        if off:t=one_tick(c,t,a.command_timeout)["after_game_time"]
                        row=observe(c,f"MCHEADLESS_DOOR_{name}_{off}",t,on,a.command_timeout);row["offset"]=off;rows.append(row)
                    need(all(x["open"]==on and x["powered"]==on for pair in rows[-1]["doors"]for x in pair),"door pair not settled")
                    phases.append({"name":name,"samples":rows})
                stage["phases"]=phases;c.send("tick unfreeze");c.wait(UNFREEZE,a.command_timeout,"door unfreeze");sprint(c,20,a.command_timeout)
            c.send(state_predicate(expected(False,True),"MCHEADLESS_DOOR_FINAL"));c.wait(marker("MCHEADLESS_DOOR_FINAL"),a.command_timeout,"door exact final")
            c.send("save-all flush");c.wait(INFO+r"Saved the game\s*$",a.command_timeout,"door save");stage["exit_code"]=c.stop(a.command_timeout)
        finally:c.cleanup()
        stage["closed"]=audit(work)
    r["status"]="pass"
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--jar",type=Path,required=True);p.add_argument("--work-dir",type=Path,required=True);p.add_argument("--java",default="java");p.add_argument("--expected-sha1",default=OFFICIAL_SHA1);p.add_argument("--accept-eula",action="store_true");p.add_argument("--ready-timeout",type=bounded_int(1,600),default=180);p.add_argument("--command-timeout",type=bounded_int(1,180),default=30);p.add_argument("--heap-mib",type=bounded_int(512,4096),default=1024)
    a=p.parse_args();r={"schema_version":1,"status":"failed","scope":"dedicated_server_no_players_no_rendering","fixture":"iron_door_two_half_power"}
    try:run(a,r)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError)as e:r["error"]=str(e)[:1000]
    except KeyboardInterrupt:r["error"]="interrupted"
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r["status"]=="pass"else 1
if __name__=="__main__":raise SystemExit(main())
