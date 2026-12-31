#!/usr/bin/env python3
"""Actual pinned Java server isolated observer pulse timeline; no player/render.
Only authored fixed block positions. Samples bracketed by actual frozen
game time; complementary predicates and ordered marker, never infer false.
No raw server/world data published."""
import argparse,json,re,resource,subprocess,sys,time
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import query_time,stable_time,freeze,one_tick,UNFREEZE,need
from anvil_probe import ProbeError,read_region,parse_chunk
WATCH=(9,200,8); OBS=(8,200,8)
AIR="minecraft:air"; STONE="minecraft:stone"
def observer(powered):
    return "minecraft:observer[facing=east,powered="+("true" if powered else "false")+"]"
CHANGE=re.compile(INFO+r"Changed the block at 9, 200, 8\.?\s*$")
def change(console,stone,tick,timeout):
    need(stable_time(console,timeout,tick)==tick,"observer edit not frozen")
    console.send("setblock 9 200 8 "+(STONE if stone else AIR))
    console.wait(CHANGE,timeout,"observer source changed")
    need(query_time(console,timeout)==tick,"time changed during observer edit")
def observe(console,token,tick,stone,timeout):
    a=query_time(console,timeout);need(a==tick,"observer sample wrong start")
    console.send(state_predicate([(WATCH,STONE if stone else AIR)],token+"_WATCH_OK"))
    console.wait(marker(token+"_WATCH_OK"),timeout,"observer watched input")
    for name,value in (("ON",True),("OFF",False)):
        console.send(state_predicate([(OBS,observer(value))],token+"_"+name))
    console.send("say "+token+"_END")
    pat=re.compile(INFO+r"(?:\[Not Secure\]\s+)?\[Server\]\s+"+re.escape(token)+r"_(ON|OFF|END)\s*$")
    seen=[];deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        m=console.wait(pat,max(.05,deadline-time.monotonic()),"observer state barrier")
        if m[1]=="END":break
        seen.append(m[1]);need(len(seen)<=1,"observer predicates ambiguous")
    else:raise Failure("observer sample missing barrier")
    need(len(seen)==1,"observer complementary predicate unconfirmed")
    b=query_time(console,timeout);need(a==b==tick,"time changed during observer query")
    return {"game_time":tick,"before":a,"after":b,"watch_stone":stone,"powered":seen[0]=="ON","predicate_count":len(seen)}
def trial(console,name,now,stone,changes,timeout):
    out=[]
    # The initial source change is always explicit and different.
    for offset in range(11):
        if offset:now=one_tick(console,now,timeout)["after_game_time"]
        edited=False
        if offset in changes:
            stone=not stone;change(console,stone,now,timeout);edited=True
        row=observe(console,f"MCHEADLESS_OBSERVER_{name}_{offset}",now,stone,timeout)
        row.update(offset=offset,edited=edited);out.append(row)
    need(not out[-1]["powered"],"observer not settled within bounded observation")
    return now,stone,out
def audit(work,stone):
    expected={WATCH:(STONE if stone else AIR,{}),OBS:("minecraft:observer",{"facing":"east","powered":"false"})}
    region=work/"smoke-world"/"region";cells=0;nonair=0
    for cz in range(-1,2):
        for cx in range(-1,2):
            parts=parse_chunk(read_region(region/f"r.{cx//32}.{cz//32}.mca",cx,cz),cx,cz)
            for sy in range(11,14):
                d=parts.get(sy);need(d is not None,"missing controlled observer section")
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16)
                    entry=d.entries[d.index_at(i)];want=expected.get(p,(AIR,{}))
                    need((entry["id"],entry["properties"])==want,"controlled observer margin mismatch")
                    cells+=1;nonair+=want[0]!=AIR
    need(cells==110592 and nonair==1+int(stone),"observer closed margin count")
    return {"verified_cells":cells,"non_air":nonair,"observer_powered":False,"watch_stone":stone}
def run(a,r):
    work,argv=prepare(a,r,None);r["runs"]=[]
    stone=False
    for phase in ("temporal","restart"):
        stage={"phase":phase};r["runs"].append(stage);c=Console(argv,work,phase)
        try:
            stage.update(c.ready(a.ready_timeout));stage["ready"]=True
            c.send("forceload add -16 -16 31 31");sprint(c,40,a.command_timeout)
            if phase=="temporal":
                for y in range(176,224,8):c.send(f"fill -16 {y} -16 31 {y+7} 31 minecraft:air")
                c.send("setblock 8 200 8 "+observer(False));sprint(c,40,a.command_timeout)
                now=freeze(c,a.command_timeout)["stable_game_time"]
                first=observe(c,"MCHEADLESS_OBSERVER_INITIAL",now,stone,a.command_timeout)
                need(not first["powered"],"observer initial not settled")
                stage["initial"]=first;stage["trials"]=[]
                # Observe rather than assume the resulting pulse timing.
                for name,changes in (("single",(0,)),("coalesce",(0,1)),("during",(0,3))):
                    now,stone,rows=trial(c,name,now,stone,changes,a.command_timeout)
                    stage["trials"].append({"name":name,"samples":rows})
                c.send("tick unfreeze");c.wait(UNFREEZE,a.command_timeout,"observer unfreeze")
                sprint(c,20,a.command_timeout)
            c.send(state_predicate([(WATCH,STONE if stone else AIR),(OBS,observer(False))],"MCHEADLESS_OBSERVER_FINAL"))
            c.wait(marker("MCHEADLESS_OBSERVER_FINAL"),a.command_timeout,"observer final")
            c.send("save-all flush");c.wait(INFO+r"Saved the game\s*$",a.command_timeout,"observer save")
            stage["exit_code"]=c.stop(a.command_timeout)
        finally:c.cleanup()
        stage["saved"]=audit(work,stone)
    if sys.platform=="linux":r["peak_child_rss_kib"]=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    r["status"]="pass"
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--jar",type=Path,required=True);p.add_argument("--work-dir",type=Path,required=True);p.add_argument("--java",default="java");p.add_argument("--expected-sha1",default=OFFICIAL_SHA1);p.add_argument("--accept-eula",action="store_true");p.add_argument("--ready-timeout",type=bounded_int(1,600),default=180);p.add_argument("--command-timeout",type=bounded_int(1,180),default=30);p.add_argument("--heap-mib",type=bounded_int(512,4096),default=1024)
    a=p.parse_args();r={"schema_version":1,"status":"failed","scope":"dedicated_server_no_players_no_rendering","fixture":"isolated_observer_temporal"}
    try:run(a,r)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError) as e:r["error"]=str(e)[:1000]
    except KeyboardInterrupt:r["error"]="interrupted"
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
