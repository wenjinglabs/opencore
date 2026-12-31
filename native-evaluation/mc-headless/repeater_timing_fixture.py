#!/usr/bin/env python3
"""Pinned vanilla 1.21.8 isolated repeater delay and short pulse observations.
No rendering/player; all samples bracketed by actual frozen integer time."""
import argparse,json,re,resource,subprocess,sys,time
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import query_time,stable_time,freeze,one_tick,UNFREEZE,need
from anvil_probe import ProbeError,read_region,parse_chunk
ROWS=((4,1),(8,2),(12,4))
AIR="minecraft:air";STONE="minecraft:stone";POWER="minecraft:redstone_block"
def state(d,on):
    return f"minecraft:repeater[delay={d},facing=west,locked=false,powered={'true' if on else 'false'}]"
def change(c,on,tick,timeout):
    need(stable_time(c,timeout,tick)==tick,"source edit not frozen")
    for z,_ in ROWS:
        c.send(f"setblock 8 201 {z} "+(POWER if on else AIR))
        c.wait(re.compile(INFO+rf"Changed the block at 8, 201, {z}\.?\s*$"),timeout,"repeater input change")
    need(query_time(c,timeout)==tick,"time changed during input commands")
def observe(c,token,tick,on,timeout):
    need(query_time(c,timeout)==tick,"sample start wrong")
    c.send(state_predicate([((8,201,z),POWER if on else AIR)for z,_ in ROWS],token+"_INPUT_OK"))
    c.wait(marker(token+"_INPUT_OK"),timeout,"exact inputs")
    # For each repeater separately, exact complementary predicates and
    # ordered barrier; don't infer a false state from silence.
    powers=[]
    for i,(z,d) in enumerate(ROWS):
        prefix=token+"_"+str(i)
        for name,power in (("ON",True),("OFF",False)):
            c.send(state_predicate([((9,201,z),state(d,power))],prefix+"_"+name))
        c.send("say "+prefix+"_END")
        pat=re.compile(INFO+r"(?:\[Not Secure\]\s+)?\[Server\]\s+"+re.escape(prefix)+r"_(ON|OFF|END)\s*$")
        seen=[];deadline=time.monotonic()+timeout
        while time.monotonic()<deadline:
            m=c.wait(pat,max(.05,deadline-time.monotonic()),"repeater state barrier")
            if m[1]=="END":break
            seen.append(m[1]);need(len(seen)<=1,"ambiguous powered predicate")
        else:raise Failure("repeater barrier missing")
        need(len(seen)==1,"no exact repeater state confirmed");powers.append(seen[0]=="ON")
    need(query_time(c,timeout)==tick,"sample time changed")
    return {"game_time":tick,"powered":powers,"input_on":on,"predicates_confirmed":len(powers)}
def timeline(c,timeout,extended=False):
    for y in range(176,224,8):c.send(f"fill -16 {y} -16 31 {y+7} 31 minecraft:air")
    for z,d in ROWS:
        c.send(f"setblock 9 200 {z} "+STONE)
        c.send(f"setblock 9 201 {z} "+state(d,False))
    sprint(c,40,timeout);now=freeze(c,timeout)["stable_game_time"];on=False
    first=observe(c,"MCHEADLESS_REPEATER_INITIAL",now,on,timeout);need(not any(first["powered"]),"nonidle initial repeater")
    phases=[]
    trials=[("on",11,{0:True}),("off",11,{0:False}),("short",19,{0:True,1:False})]
    if extended:trials.extend([("re_power",11,{0:True}),("drop_repower",11,{0:False,1:True}),("final_off",11,{0:False})])
    for name,length,edits in trials:
        samples=[]
        for off in range(length):
            if off:now=one_tick(c,now,timeout)["after_game_time"]
            if off in edits:
                on=edits[off];change(c,on,now,timeout)
            r=observe(c,f"MCHEADLESS_REPEATER_{name}_{off}",now,on,timeout)
            r.update(offset=off,edited=off in edits);samples.append(r)
        phases.append({"name":name,"samples":samples})
    need(not on and not any(phases[-1]["samples"][-1]["powered"]),"repeaters not settled")
    c.send("tick unfreeze");c.wait(UNFREEZE,timeout,"repeater unfreeze");sprint(c,20,timeout)
    return {"initial":first,"phases":phases}
def audit(work):
    expected={}
    for z,d in ROWS:
        expected[(9,200,z)]=(STONE,{})
        expected[(9,201,z)]=("minecraft:repeater",{"delay":str(d),"facing":"west","locked":"false","powered":"false"})
    region=work/"smoke-world"/"region";cells=nonair=0
    for cz in range(-1,2):
        for cx in range(-1,2):
            parts=parse_chunk(read_region(region/f"r.{cx//32}.{cz//32}.mca",cx,cz),cx,cz)
            for sy in range(11,14):
                d=parts.get(sy);need(d is not None,"missing controlled repeater section")
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16)
                    row=d.entries[d.index_at(i)];want=expected.get(p,(AIR,{}))
                    need((row["id"],row["properties"])==want,"controlled repeater margin differs")
                    cells+=1;nonair+=want[0]!=AIR
    need(cells==110592 and nonair==6,"incomplete repeater closed margin")
    return {"cells":cells,"non_air":nonair,"all_unpowered":True}
def run(a,r):
    work,argv=prepare(a,r,None);r["runs"]=[]
    for phase in ("temporal","restart"):
        stage={"phase":phase};r["runs"].append(stage);c=Console(argv,work,phase)
        try:
            stage.update(c.ready(a.ready_timeout));stage["ready"]=True
            c.send("forceload add -16 -16 31 31");sprint(c,40,a.command_timeout)
            if phase=="temporal":stage["timeline"]=timeline(c,a.command_timeout,a.extended)
            c.send(state_predicate([((8,201,z),AIR)for z,_ in ROWS]+[((9,201,z),state(d,False))for z,d in ROWS],"MCHEADLESS_REPEATER_FINAL"))
            c.wait(marker("MCHEADLESS_REPEATER_FINAL"),a.command_timeout,"repeater final")
            c.send("save-all flush");c.wait(INFO+r"Saved the game\s*$",a.command_timeout,"repeater save")
            stage["exit_code"]=c.stop(a.command_timeout)
        finally:c.cleanup()
        stage["saved"]=audit(work)
    if sys.platform=="linux":r["peak_child_rss_kib"]=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    r["status"]="pass"
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--jar",type=Path,required=True);p.add_argument("--work-dir",type=Path,required=True);p.add_argument("--java",default="java");p.add_argument("--expected-sha1",default=OFFICIAL_SHA1);p.add_argument("--accept-eula",action="store_true");p.add_argument("--ready-timeout",type=bounded_int(1,600),default=180);p.add_argument("--command-timeout",type=bounded_int(1,180),default=30);p.add_argument("--heap-mib",type=bounded_int(512,4096),default=1024);p.add_argument("--extended",action="store_true")
    a=p.parse_args();r={"schema_version":1,"status":"failed","scope":"dedicated_server_no_players_no_rendering","fixture":"isolated_repeater_timing"}
    try:run(a,r)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError) as e:r["error"]=str(e)[:1000]
    except KeyboardInterrupt:r["error"]="interrupted"
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r["status"]=="pass"else 1
if __name__=="__main__":raise SystemExit(main())
