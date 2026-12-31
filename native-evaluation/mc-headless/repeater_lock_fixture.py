#!/usr/bin/env python3
"""Actual isolated repeater side-lock timeline (pinned vanilla 1.21.8).
No players/UI; exact integer frozen time and complementary state gates."""
import argparse,json,re,resource,subprocess,sys,time
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import query_time,stable_time,freeze,one_tick,UNFREEZE,need
from anvil_probe import ProbeError,read_region,parse_chunk
ROWS=((3,1),(8,2),(13,4))
AIR="minecraft:air";STONE="minecraft:stone";POWER="minecraft:redstone_block"
def main_state(d,locked,powered):
    return f"minecraft:repeater[delay={d},facing=west,locked={'true' if locked else 'false'},powered={'true' if powered else 'false'}]"
def side_state(powered):
    return "minecraft:repeater[delay=1,facing=north,locked=false,powered="+("true" if powered else "false")+"]"
def inputs(side,main):
    return [((9,201,z-2),POWER if side else AIR)for z,_ in ROWS]+[((8,201,z),POWER if main else AIR)for z,_ in ROWS]
def change(c,which,on,tick,timeout):
    need(stable_time(c,timeout,tick)==tick,"locked input edit not frozen")
    for z,_ in ROWS:
        x,zz=(9,z-2) if which=="side" else (8,z)
        c.send(f"setblock {x} 201 {zz} "+(POWER if on else AIR))
        c.wait(re.compile(INFO+rf"Changed the block at {x}, 201, {zz}\.?\s*$"),timeout,"locked input change")
    need(query_time(c,timeout)==tick,"time changed during locked input commands")
def choose(c,prefix,choices,timeout):
    for i,(pos,state) in enumerate(choices):c.send(state_predicate([(pos,state)],prefix+"_"+str(i)))
    c.send("say "+prefix+"_END")
    pat=re.compile(INFO+r"(?:\[Not Secure\]\s+)?\[Server\]\s+"+re.escape(prefix)+r"_([0-9]+|END)\s*$")
    seen=[];deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        m=c.wait(pat,max(.05,deadline-time.monotonic()),"locked repeater complementary barrier")
        if m[1]=="END":break
        val=int(m[1]);need(0<=val<len(choices),"unknown predicate");seen.append(val);need(len(seen)<=1,"ambiguous repeater predicate")
    else:raise Failure("missing repeater barrier")
    need(len(seen)==1,"no exact state confirmed");return seen[0]
def observe(c,token,tick,side,main,timeout):
    need(query_time(c,timeout)==tick,"locked sample wrong start")
    c.send(state_predicate(inputs(side,main),token+"_INPUTS_OK"));c.wait(marker(token+"_INPUTS_OK"),timeout,"exact input states")
    out=[]
    for i,(z,d) in enumerate(ROWS):
        choices=[((9,201,z),main_state(d,locked,powered)) for locked in (False,True) for powered in (False,True)]
        v=choose(c,token+"_M"+str(i),choices,timeout)
        s=choose(c,token+"_S"+str(i),[((9,201,z-1),side_state(False)),((9,201,z-1),side_state(True))],timeout)
        out.append({"delay":d,"locked":v>=2,"powered":v%2==1,"side_powered":s==1})
    need(query_time(c,timeout)==tick,"locked sample time moved")
    return {"game_time":tick,"side_input":side,"main_input":main,"rows":out}
def timeline(c,timeout):
    for y in range(176,224,8):c.send(f"fill -16 {y} -16 31 {y+7} 31 minecraft:air")
    for z,d in ROWS:
        for zz in (z,z-1):c.send(f"setblock 9 200 {zz} "+STONE)
        c.send(f"setblock 9 201 {z} "+main_state(d,False,False))
        c.send(f"setblock 9 201 {z-1} "+side_state(False))
    sprint(c,40,timeout);now=freeze(c,timeout)["stable_game_time"];side=main=False
    initial=observe(c,"MCHEADLESS_LOCK_INITIAL",now,side,main,timeout)
    need(not any(r["locked"]or r["powered"]or r["side_powered"]for r in initial["rows"]),"not settled initially")
    phases=[]
    for name,length,which,on in (("lock",7,"side",True),("input_while_locked",11,"main",True),("unlock_on",13,"side",False),("relock",7,"side",True),("remove_while_locked",11,"main",False),("unlock_off",13,"side",False)):
        samples=[]
        for t in range(length):
            if t:now=one_tick(c,now,timeout)["after_game_time"]
            if t==0:
                change(c,which,on,now,timeout)
                if which=="side":side=on
                else:main=on
            r=observe(c,f"MCHEADLESS_LOCK_{name}_{t}",now,side,main,timeout);r["offset"]=t;samples.append(r)
        phases.append({"name":name,"samples":samples})
    need(not side and not main and not any(r["locked"]or r["powered"]or r["side_powered"]for r in phases[-1]["samples"][-1]["rows"]),"not settled finally")
    c.send("tick unfreeze");c.wait(UNFREEZE,timeout,"lock unfreeze");sprint(c,20,timeout)
    return {"initial":initial,"phases":phases}
def audit(work):
    expected={}
    for z,d in ROWS:
        for zz in (z,z-1):expected[(9,200,zz)]=(STONE,{})
        expected[(9,201,z)]=("minecraft:repeater",{"delay":str(d),"facing":"west","locked":"false","powered":"false"})
        expected[(9,201,z-1)]=("minecraft:repeater",{"delay":"1","facing":"north","locked":"false","powered":"false"})
    region=work/"smoke-world"/"region";cells=nonair=0
    for cz in range(-1,2):
        for cx in range(-1,2):
            parts=parse_chunk(read_region(region/f"r.{cx//32}.{cz//32}.mca",cx,cz),cx,cz)
            for sy in range(11,14):
                d=parts.get(sy);need(d is not None,"missing locked fixture section")
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16)
                    row=d.entries[d.index_at(i)];want=expected.get(p,(AIR,{}))
                    need((row["id"],row["properties"])==want,"locked repeater controlled margin differs")
                    nonair+=want[0]!=AIR;cells+=1
    need(cells==110592 and nonair==12,"locked fixture incomplete audit")
    return {"cells":cells,"non_air":nonair,"all_unpowered_unlocked":True}
def run(a,r):
    work,argv=prepare(a,r,None);r["runs"]=[]
    for phase in ("temporal","restart"):
        stage={"phase":phase};r["runs"].append(stage);c=Console(argv,work,phase)
        try:
            stage.update(c.ready(a.ready_timeout));stage["ready"]=True
            c.send("forceload add -16 -16 31 31");sprint(c,40,a.command_timeout)
            if phase=="temporal":stage["timeline"]=timeline(c,a.command_timeout)
            states=inputs(False,False)+[((9,201,z),main_state(d,False,False))for z,d in ROWS]+[((9,201,z-1),side_state(False))for z,_ in ROWS]
            c.send(state_predicate(states,"MCHEADLESS_LOCK_FINAL"));c.wait(marker("MCHEADLESS_LOCK_FINAL"),a.command_timeout,"locked final")
            c.send("save-all flush");c.wait(INFO+r"Saved the game\s*$",a.command_timeout,"locked save")
            stage["exit_code"]=c.stop(a.command_timeout)
        finally:c.cleanup()
        stage["saved"]=audit(work)
    if sys.platform=="linux":r["peak_child_rss_kib"]=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    r["status"]="pass"
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--jar",type=Path,required=True);p.add_argument("--work-dir",type=Path,required=True);p.add_argument("--java",default="java");p.add_argument("--expected-sha1",default=OFFICIAL_SHA1);p.add_argument("--accept-eula",action="store_true");p.add_argument("--ready-timeout",type=bounded_int(1,600),default=180);p.add_argument("--command-timeout",type=bounded_int(1,180),default=30);p.add_argument("--heap-mib",type=bounded_int(512,4096),default=1024)
    a=p.parse_args();r={"schema_version":1,"status":"failed","scope":"dedicated_server_no_players_no_rendering","fixture":"isolated_repeater_side_lock"}
    try:run(a,r)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError) as e:r["error"]=str(e)[:1000]
    except KeyboardInterrupt:r["error"]="interrupted"
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r["status"]=="pass"else 1
if __name__=="__main__":raise SystemExit(main())
