#!/usr/bin/env python3
"""Pinned vanilla 1.21.8 stone/oak pressure plate item-entity activation and release timeline.
Authored isolated tagged item fixtures; no players or UI.
"""
import argparse,json,re,subprocess
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import freeze,stable_time,one_tick,UNFREEZE,need,query_time
from repeater_lock_fixture import choose
from anvil_probe import ProbeError,read_region,parse_chunk
AIR="minecraft:air";STONE="minecraft:stone"
PLATES=((4,"minecraft:stone_pressure_plate"),(12,"minecraft:oak_pressure_plate"))
SEL="@e[tag=opencore_plate,x=-16,y=176,z=-16,dx=47,dy=47,dz=47]"
def plate(name,on):return name+"[powered="+("true" if on else "false")+"]"
def count(c,t,current,timeout):
    c.send("scoreboard players set #count platecount -1")
    c.send("execute store result score #count platecount if entity "+SEL)
    c.send(f"execute if score #count platecount matches {current} run say {t}_COUNT")
    c.wait(marker(t+"_COUNT"),timeout,"tagged entity exact count")
def observe(c,tag,tick,entities,timeout):
    need(query_time(c,timeout)==tick,"pressure plate observation not frozen")
    count(c,tag,entities,timeout)
    states=[]
    for z,n in PLATES:
        x=choose(c,tag+"_"+str(z),[((8,201,z),plate(n,on))for on in (False,True)],timeout)
        states.append(x==1)
    need(query_time(c,timeout)==tick,"pressure observation moved clock")
    return {"game_time":tick,"entities":entities,"powered":states}
def summon(c,typ,t,timeout):
    need(stable_time(c,timeout,t)==t,"pressure spawn not frozen")
    need(typ=="item","only controlled item fixture")
    payload='{Item:{id:"minecraft:stick",count:1},NoGravity:1b,Motion:[0.0d,0.0d,0.0d],PickupDelay:32767s,Age:-32768s,Tags:["opencore_plate"]}'
    name="minecraft:item"
    for z,_ in PLATES:
        c.send(f"summon {name} 8.5 201.0625 {z+0.5} "+payload)
        c.wait(INFO+r"Summoned new .+\s*$",timeout,"exact summon acknowledgement")
    count(c,"MCHEADLESS_PLATE_SPAWN_"+typ,2,timeout);need(query_time(c,timeout)==t,"summon moved clock")
    # A separate exact type-and-tag count confirms both spawned entities.
    c.send("scoreboard players set #count platecount -1")
    c.send("execute store result score #count platecount if entity @e[type="+name+",tag=opencore_plate,x=-16,y=176,z=-16,dx=47,dy=47,dz=47]")
    c.send("execute if score #count platecount matches 2 run say MCHEADLESS_PLATE_TYPE_"+typ)
    c.wait(marker("MCHEADLESS_PLATE_TYPE_"+typ),timeout,"entity type exact")
def remove(c,typ,t,timeout):
    need(stable_time(c,timeout,t)==t,"pressure remove not frozen");c.send("kill "+SEL);c.wait(INFO+r"Killed 2 entities\s*$",timeout,"exact remove acknowledgement")
    count(c,"MCHEADLESS_PLATE_REMOVE_"+typ,0,timeout);need(query_time(c,timeout)==t,"remove moved clock")
def audit(work):
    expected={}
    for z,n in PLATES:expected[(8,200,z)]=(STONE,{});expected[(8,201,z)]=(n,{"powered":"false"})
    region=work/"smoke-world"/"region";cells=nonair=0
    for cz in range(-1,2):
        for cx in range(-1,2):
            chunk=parse_chunk(read_region(region/f"r.{cx//32}.{cz//32}.mca",cx,cz),cx,cz)
            for sy in range(11,14):
                d=chunk.get(sy);need(d is not None,"plate margin section absent")
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16);row=d.entries[d.index_at(i)];want=expected.get(p,(AIR,{}))
                    need((row["id"],row["properties"])==want,"plate margin differs");cells+=1;nonair+=want[0]!=AIR
    need((cells,nonair)==(110592,4),"plate audit incomplete")
    return {"cells":cells,"non_air":nonair,"both_unpowered":True}
def run(a,r):
    work,argv=prepare(a,r,None);r["runs"]=[]
    for phase in ("temporal","restart"):
        stage={"phase":phase};r["runs"].append(stage);c=Console(argv,work,phase)
        try:
            stage.update(c.ready(a.ready_timeout));c.send("forceload add -16 -16 31 31");sprint(c,40,a.command_timeout)
            if phase=="temporal":
                c.send("gamerule randomTickSpeed 0");c.wait(INFO+r"Gamerule randomTickSpeed is now set to: 0\s*$",a.command_timeout,"random ticks disabled")
                c.send("scoreboard objectives add platecount dummy");c.wait(INFO+r"Created new objective \[platecount\]\s*$",a.command_timeout,"entity count objective")
                for y in range(176,224,8):c.send(f"fill -16 {y} -16 31 {y+7} 31 "+AIR)
                for z,n in PLATES:
                    c.send(f"setblock 8 200 {z} "+STONE);c.send(f"setblock 8 201 {z} "+plate(n,False))
                sprint(c,40,a.command_timeout);t=freeze(c,a.command_timeout)["stable_game_time"]
                init=observe(c,"MCHEADLESS_PLATE_INITIAL",t,0,a.command_timeout);need(init["powered"]==[False,False],"initial not unpowered");stage["initial"]=init
                phases=[]
                for typ,expected in (("item",[False,True]),):
                    summon(c,typ,t,a.command_timeout);rows=[]
                    for off in range(10):
                        if off:t=one_tick(c,t,a.command_timeout)["after_game_time"]
                        row=observe(c,f"MCHEADLESS_PLATE_{typ}_ON_{off}",t,2,a.command_timeout);row["offset"]=off;rows.append(row)
                    need(rows[-1]["powered"]==expected,"plate entity activation differs");phases.append({"name":typ+"_on","samples":rows})
                    remove(c,typ,t,a.command_timeout);rows=[]
                    for off in range(26):
                        if off:t=one_tick(c,t,a.command_timeout)["after_game_time"]
                        row=observe(c,f"MCHEADLESS_PLATE_{typ}_OFF_{off}",t,0,a.command_timeout);row["offset"]=off;rows.append(row)
                        if row["powered"]==[False,False] and off>=2:break
                    need(rows[-1]["powered"]==[False,False],"plates did not release");phases.append({"name":typ+"_off","samples":rows})
                stage["phases"]=phases;c.send("tick unfreeze");c.wait(UNFREEZE,a.command_timeout,"plate unfreeze");sprint(c,20,a.command_timeout)
            count(c,"MCHEADLESS_PLATE_FINAL_"+phase,0,a.command_timeout)
            c.send(state_predicate([((8,200,z),STONE)for z,n in PLATES]+[((8,201,z),plate(n,False))for z,n in PLATES],"MCHEADLESS_PLATE_FINAL"))
            c.wait(marker("MCHEADLESS_PLATE_FINAL"),a.command_timeout,"plate exact final")
            c.send("save-all flush");c.wait(INFO+r"Saved the game\s*$",a.command_timeout,"plate save");stage["exit_code"]=c.stop(a.command_timeout)
        finally:c.cleanup()
        stage["closed"]=audit(work)
    r["status"]="pass"
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--jar",type=Path,required=True);p.add_argument("--work-dir",type=Path,required=True);p.add_argument("--java",default="java");p.add_argument("--expected-sha1",default=OFFICIAL_SHA1);p.add_argument("--accept-eula",action="store_true");p.add_argument("--ready-timeout",type=bounded_int(1,600),default=180);p.add_argument("--command-timeout",type=bounded_int(1,180),default=30);p.add_argument("--heap-mib",type=bounded_int(512,4096),default=1024)
    a=p.parse_args();r={"schema_version":1,"status":"failed","scope":"dedicated_server_no_players_no_rendering","fixture":"pressure_plate_item_category"}
    try:run(a,r)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError)as e:r["error"]=str(e)[:1000]
    except KeyboardInterrupt:r["error"]="interrupted"
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r["status"]=="pass"else 1
if __name__=="__main__":raise SystemExit(main())
