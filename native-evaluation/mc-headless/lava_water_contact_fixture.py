#!/usr/bin/env python3
"""Pinned vanilla 1.21.8 sealed horizontal water/lava contact reference.
Two authored basins: explicit source and explicit level-1 lava. No flowing
network, random ticks, player, UI, mod or general fluid physics claim."""
import argparse,json,re,subprocess
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import freeze,stable_time,one_tick,UNFREEZE,need,query_time
from repeater_lock_fixture import choose
from anvil_probe import ProbeError,read_region,parse_chunk
AIR="minecraft:air";STONE="minecraft:stone";WATER="minecraft:water[level=0]"
BASINS=((4,0,"minecraft:obsidian"),(12,1,"minecraft:cobblestone"))
def lava(level):return f"minecraft:lava[level={level}]"
def walls(z):
    return {(x,200,z) for x in (8,9)}|{(x,202,z) for x in (8,9)}|{(7,201,z),(10,201,z)}|{(x,201,zz) for x in (8,9)for zz in(z-1,z+1)}
def observe(c,tag,tick,timeout):
    need(query_time(c,timeout)==tick,"lava contact observation not frozen")
    c.send(state_predicate([((9,201,z),WATER)for z,_,_ in BASINS],tag+"_WATER"))
    c.wait(marker(tag+"_WATER"),timeout,"exact water source")
    states=[]
    for i,(z,l,result) in enumerate(BASINS):
        choices=[((8,201,z),s)for s in (AIR,lava(l),result)]
        v=choose(c,tag+"_B"+str(i),choices,timeout)
        states.append(("air","lava","product")[v])
    need(query_time(c,timeout)==tick,"lava contact observation moved clock")
    return {"game_time":tick,"states":states}
def audit(work):
    expected={}
    for z,_,result in BASINS:
        expected.update({p:(STONE,{})for p in walls(z)})
        expected[(8,201,z)]=(result,{})
        expected[(9,201,z)]=("minecraft:water",{"level":"0"})
    region=work/"smoke-world"/"region";cells=nonair=0
    for cz in range(-1,2):
        for cx in range(-1,2):
            chunk=parse_chunk(read_region(region/f"r.{cx//32}.{cz//32}.mca",cx,cz),cx,cz)
            for sy in range(11,14):
                d=chunk.get(sy);need(d is not None,"lava margin section absent")
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16)
                    row=d.entries[d.index_at(i)];want=expected.get(p,(AIR,{}))
                    need((row["id"],row["properties"])==want,"lava sealed fixture margin differs")
                    nonair+=want[0]!=AIR;cells+=1
    need(cells==110592 and nonair==len(expected),"lava audit incomplete")
    return {"cells":cells,"non_air":nonair,"source_contact":"obsidian","level1_contact":"cobblestone","water_sources":2}
def run(a,r):
    work,argv=prepare(a,r,None);r["runs"]=[]
    for phase in ("temporal","restart"):
        stage={"phase":phase};r["runs"].append(stage);c=Console(argv,work,phase)
        try:
            stage.update(c.ready(a.ready_timeout));c.send("forceload add -16 -16 31 31");sprint(c,40,a.command_timeout)
            if phase=="temporal":
                c.send("gamerule randomTickSpeed 0");c.wait(INFO+r"Gamerule randomTickSpeed is now set to: 0\s*$",a.command_timeout,"random ticks disabled")
                for y in range(176,224,8):c.send(f"fill -16 {y} -16 31 {y+7} 31 "+AIR)
                for z,_,_ in BASINS:
                    for x,y,zz in sorted(walls(z)):c.send(f"setblock {x} {y} {zz} "+STONE)
                    c.send(f"setblock 9 201 {z} "+WATER)
                    # Keep water from flowing into the as-yet-unfilled opposing
                    # cell during the settling ticks; explicit replace below.
                    c.send(f"setblock 8 201 {z} "+STONE)
                sprint(c,40,a.command_timeout);t=freeze(c,a.command_timeout)["stable_game_time"]
                c.send(state_predicate([((8,201,z),STONE)for z,_,_ in BASINS]+[((9,201,z),WATER)for z,_,_ in BASINS],"MCHEADLESS_LAVA_CONTACT_INITIAL"))
                c.wait(marker("MCHEADLESS_LAVA_CONTACT_INITIAL"),a.command_timeout,"exact initial sealed basins")
                need(stable_time(c,a.command_timeout,t)==t,"initial frozen time")
                for z,l,_ in BASINS:
                    c.send(f"setblock 8 201 {z} "+lava(l))
                    c.wait(re.compile(INFO+rf"Changed the block at 8, 201, {z}\.?\s*$"),a.command_timeout,"explicit lava contact")
                need(query_time(c,a.command_timeout)==t,"contact mutation moved clock")
                rows=[]
                for offset in range(41):
                    if offset:t=one_tick(c,t,a.command_timeout)["after_game_time"]
                    row=observe(c,f"MCHEADLESS_LAVA_CONTACT_{offset}",t,a.command_timeout);row["offset"]=offset;rows.append(row)
                    if row["states"]==["product","product"] and offset>=2:break
                need(rows[-1]["states"]==["product","product"],"lava contact products not settled");stage["observations"]=rows
                c.send("tick unfreeze");c.wait(UNFREEZE,a.command_timeout,"unfreeze");sprint(c,40,a.command_timeout)
            c.send(state_predicate([((8,201,z),result)for z,_,result in BASINS]+[((9,201,z),WATER)for z,_,_ in BASINS],"MCHEADLESS_LAVA_CONTACT_FINAL"))
            c.wait(marker("MCHEADLESS_LAVA_CONTACT_FINAL"),a.command_timeout,"lava contact final")
            c.send("save-all flush");c.wait(INFO+r"Saved the game\s*$",a.command_timeout,"lava save");stage["exit_code"]=c.stop(a.command_timeout)
        finally:c.cleanup()
        stage["closed"]=audit(work)
    r["status"]="pass"
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--jar",type=Path,required=True);p.add_argument("--work-dir",type=Path,required=True);p.add_argument("--java",default="java");p.add_argument("--expected-sha1",default=OFFICIAL_SHA1);p.add_argument("--accept-eula",action="store_true");p.add_argument("--ready-timeout",type=bounded_int(1,600),default=180);p.add_argument("--command-timeout",type=bounded_int(1,180),default=30);p.add_argument("--heap-mib",type=bounded_int(512,4096),default=1024)
    a=p.parse_args();r={"schema_version":1,"status":"failed","scope":"dedicated_server_no_players_no_rendering","fixture":"sealed_horizontal_lava_water_contact"}
    try:run(a,r)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError)as e:r["error"]=str(e)[:1000]
    except KeyboardInterrupt:r["error"]="interrupted"
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r["status"]=="pass"else 1
if __name__=="__main__":raise SystemExit(main())
