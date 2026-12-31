#!/usr/bin/env python3
"""Real vanilla 1.21.8 frozen game-time direct lamp transition reference.

No clients, assets, new download or shared-runner changes. Every temporal
sample is bracketed by the actual integer game-time command before/after.
One-tick stepping is accepted only upon exact increment and stable refreeze.
"""
import argparse
import json
import re
import resource
import subprocess
import sys
import time
from pathlib import Path
from mc_server import (INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate)
from water_channel_fixture import prepare,sprint
from anvil_probe import (ProbeError,read_region,parse_chunk,export_section)
import hashlib,os

ORIGIN=(0,192,0)
CLEAR_MIN=(-16,176,-16)
CLEAR_MAX=(31,223,31)
SOURCE=(8,200,8)
LAMP=(9,200,8)
AIR="minecraft:air"
POWER="minecraft:redstone_block"
LAMP_ID="minecraft:redstone_lamp"
# Only explicit anchored messages from the INFO logger can acknowledge a
# stage. Actual game time—not sleep durations—establishes one-tick stepping.
FREEZE=re.compile(INFO+r"(?P<message>(?:The )?game is (?:now )?frozen\.?)\s*$",re.I)
UNFREEZE=re.compile(INFO+r"(?P<message>(?:The )?game is (?:now )?(?:running normally|no longer frozen|unfrozen)\.?)\s*$",re.I)
STEP=re.compile(INFO+r"(?P<message>(?:Stepping(?: the game)?(?: for)?|(?:The )?game is stepping(?: for)?) 1 tick(?:s|\(s\))?\.?)\s*$",re.I)
GAME_TIME=re.compile(INFO+r"The time is ([0-9]+)\.?\s*$")
SOURCE_CHANGED=re.compile(INFO+r"Changed the block at 8, 200, 8\.?\s*$")
DOC_URL="https://feedback.minecraft.net/hc/en-us/articles/21968446892173-Minecraft-Java-Edition-1-20-3"

def need(ok,message):
    if not ok:raise Failure(message)

def lamp_block(lit):
    return LAMP_ID+"[lit="+("true" if lit else "false")+"]"

def query_time(console,timeout):
    console.send("time query gametime")
    m=console.wait(GAME_TIME,timeout,"query_gametime")
    t=int(m[1])
    # Query returns modulo signed-int range; new disposable world's runtime
    # is far below wrap. Do not silently unwrap a discontinuity.
    need(0<=t<2**31,"invalid game time")
    return t

def stable_time(console,timeout,expected=None):
    a=query_time(console,timeout)
    time.sleep(.25) # only to allow real server activity; never a tick counter
    b=query_time(console,timeout)
    need(a==b and (expected is None or b==expected),"game time did not refreeze or advanced unexpectedly")
    return b

def freeze(console,timeout):
    console.send("tick freeze")
    msg=console.wait(FREEZE,timeout,"tick_freeze")["message"]
    return {"response":msg,"stable_game_time":stable_time(console,timeout)}

def one_tick(console,before,timeout):
    need(stable_time(console,timeout,before)==before,"step precondition not frozen")
    console.send("tick step 1t")
    msg=console.wait(STEP,timeout,"tick_step_ack")["message"]
    deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        v=query_time(console,max(.05,deadline-time.monotonic()))
        if v==before+1:break
        need(v==before,"step advanced a different number of game ticks")
        time.sleep(.02)
    else:raise Failure("step never advanced exactly one game tick")
    stable=stable_time(console,timeout,before+1)
    return {"request":"tick step 1t","response":msg,"before_game_time":before,
            "after_game_time":v,"stable_game_time":stable}

def observe(console,token,tick,source_on,timeout):
    before=query_time(console,timeout)
    need(before==tick,"sample started outside the intended game tick")
    source_state=POWER if source_on else AIR
    console.send(state_predicate([(SOURCE,source_state)],token+"_SOURCE_OK"))
    console.wait(marker(token+"_SOURCE_OK"),timeout,"sample_source")
    # Complementary predicates plus ordered barrier; never assume a missing
    # true marker implies false. Both / neither -> ambiguous failure.
    for name,lit in (("LIT",True),("UNLIT",False)):
        console.send(state_predicate([(LAMP,lamp_block(lit))],token+"_"+name))
    console.send("say "+token+"_END")
    pattern=re.compile(INFO+r"(?:\[Not Secure\]\s+)?\[Server\]\s+"+re.escape(token)+r"_(LIT|UNLIT|END)\s*$")
    seen=[];deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        m=console.wait(pattern,max(.05,deadline-time.monotonic()),"lamp_predicate_barrier")
        if m[1]=="END":break
        seen.append(m[1])
        need(len(seen)<=1,"ambiguous lamp predicate outputs")
    else:raise Failure("lamp sample missing ordered barrier")
    need(len(seen)==1,"neither lamp state was actually confirmed")
    after=query_time(console,timeout)
    need(after==before==tick,"game time changed during lamp sample")
    return {"token":token,"game_time":tick,"game_time_before":before,"game_time_after":after,
            "source_on":source_on,"source_predicate_verified":True,"lamp_lit":seen[0]=="LIT","predicate_count":len(seen)}

def change_source(console,on,tick,timeout):
    need(stable_time(console,timeout,tick)==tick,"source mutation not frozen")
    console.send("setblock 8 200 8 "+(POWER if on else AIR))
    m=console.wait(SOURCE_CHANGED,timeout,"source_setblock_response")
    after=query_time(console,timeout)
    need(after==tick,"game time changed during frozen source command")
    return {"source_on":on,"game_time":tick,"response":"Changed the block at 8, 200, 8","after_game_time":after}

def setup(console,timeout):
    console.send("forceload add -16 -16 31 31")
    pre=sprint(console,40,timeout)
    for y in range(176,224,8):console.send(f"fill -16 {y} -16 31 {y+7} 31 minecraft:air")
    console.send("setblock 9 200 8 "+lamp_block(False))
    console.send("setblock 8 200 8 "+POWER)
    settle=sprint(console,40,timeout)
    return {"preload":pre,"settle":settle}

def timeline(console,timeout,r=None):
    if r is None:r={}
    r["setup"]=setup(console,timeout)
    r["freeze"]=freeze(console,timeout)
    start=r["freeze"]["stable_game_time"]
    initial=observe(console,"MCHEADLESS_LAMP_INITIAL",start,True,timeout)
    need(initial["lamp_lit"],"initial isolated direct power did not light lamp")
    r["initial"]=initial
    r["removal_command"]=change_source(console,False,start,timeout)
    samples=[];r["removal_samples"]=samples;now=start;first_off=None
    for offset in range(0,11):
        st=None
        if offset:
            st=one_tick(console,now,timeout);now=st["after_game_time"]
        sample=observe(console,"MCHEADLESS_LAMP_REMOVE_"+str(offset),now,False,timeout)
        sample["offset_ticks"]=offset
        if st is not None:sample["step"]=st
        samples.append(sample)
        if not sample["lamp_lit"] and first_off is None:first_off=offset
        if first_off is not None:
            need(not sample["lamp_lit"],"lamp relit without source")
            if offset>=first_off+2:break
    r["removal_samples"]=samples;r["first_unlit_offset"]=first_off
    need(first_off is not None,"no unlit state in bounded observed timeline")
    r["restore_command"]=change_source(console,True,now,timeout)
    restore=[];r["restoration_samples"]=restore;restored=None
    for offset in range(0,7):
        st=None
        if offset:st=one_tick(console,now,timeout);now=st["after_game_time"]
        sample=observe(console,"MCHEADLESS_LAMP_RESTORE_"+str(offset),now,True,timeout)
        sample["offset_ticks"]=offset
        if st is not None:sample["step"]=st
        restore.append(sample)
        if sample["lamp_lit"]:
            restored=offset;break
    r["restoration_samples"]=restore;r["first_restored_lit_offset"]=restored
    need(restored is not None,"lamp never relit after source restoration")
    # Additional controlled re-power-before-due trial when the first observed
    # delay was at least two whole game ticks. This does not assume cancellation
    # behavior; observe all states through and two ticks beyond prior due time.
    if first_off>=2:
        trial={"samples":[]};r["repower_before_due_trial"]=trial
        trial["removal_command"]=change_source(console,False,now,timeout)
        sample=observe(console,"MCHEADLESS_LAMP_CANCEL_REMOVE_0",now,False,timeout);sample["offset_ticks"]=0;trial["samples"].append(sample)
        st=one_tick(console,now,timeout);now=st["after_game_time"]
        sample=observe(console,"MCHEADLESS_LAMP_CANCEL_REMOVE_1",now,False,timeout);sample.update(offset_ticks=1,step=st);trial["samples"].append(sample)
        need(sample["lamp_lit"],"re-power trial reached unlit earlier than observed delay")
        trial["restoration_command"]=change_source(console,True,now,timeout)
        sample=observe(console,"MCHEADLESS_LAMP_CANCEL_RESTORE_1",now,True,timeout);sample["offset_ticks"]=1;trial["samples"].append(sample)
        for offset in range(2,first_off+3):
            st=one_tick(console,now,timeout);now=st["after_game_time"]
            sample=observe(console,"MCHEADLESS_LAMP_CANCEL_POWERED_"+str(offset),now,True,timeout);sample.update(offset_ticks=offset,step=st);trial["samples"].append(sample)
        trial["repower_offset_ticks"]=1;trial["observed_lit_after_repower"]=all(s["lamp_lit"] for s in trial["samples"][2:])
        need(trial["observed_lit_after_repower"],"re-powered lamp extinguished within observed due-time window")
        r["repower_before_due_trial"]=trial
    else:r["repower_before_due_trial"]=None
    console.send("tick unfreeze")
    r["unfreeze_response"]=console.wait(UNFREEZE,timeout,"tick_unfreeze")["message"]
    r["post_unfreeze_settle"]=sprint(console,20,timeout)
    console.send(state_predicate([(SOURCE,POWER),(LAMP,lamp_block(True))],"MCHEADLESS_LAMP_FINAL_ON"))
    console.wait(marker("MCHEADLESS_LAMP_FINAL_ON"),timeout,"final_powered_state")
    return r

def audit_saved(work,phase):
    source=Path(work)/"smoke-world"/"region";expected={SOURCE:(POWER,{}),LAMP:(LAMP_ID,{"lit":"true"})}
    cells=0;nonair=0
    try:
        for cz in range(-1,2):
            for cx in range(-1,2):
                parts=parse_chunk(read_region(source/f"r.{cx//32}.{cz//32}.mca",cx,cz),cx,cz)
                for sy in range(11,14):
                    b=parts.get(sy);need(b is not None,"missing closed lamp margin block section")
                    for i in range(4096):
                        p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16)
                        row=b.entries[b.index_at(i)];want=expected.get(p,(AIR,{}))
                        need(row["id"]==want[0] and row["properties"]==want[1],"closed lamp margin differs at fixed fixture position "+str(p))
                        nonair+=want[0]!=AIR;cells+=1
        section=export_section(source,ORIGIN)
    except ProbeError as e:raise Failure("closed lamp Anvil read: "+e.code) from None
    need(cells==110592 and nonair==2,"incomplete lamp margin audit")
    for i,j in enumerate(section["states"]):
        p=(ORIGIN[0]+i%16,ORIGIN[1]+i//256,ORIGIN[2]+(i//16)%16)
        row=section["palette"][j];want=expected.get(p,(AIR,{}))
        need((row["id"],row["properties"])==want,"closed lamp target differs")
    path=Path(work)/f"lamp-timing-private-{phase}-x0-y192-z0.json"
    data=json.dumps(section,ensure_ascii=True,separators=(",",":")).encode("utf-8")
    need(len(data)<=512*1024,"lamp private snapshot too large")
    fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,"wb")as f:f.write(data)
    return {"phase":phase,"target_cells_verified":4096,"margin_block_cells_verified":cells,"non_air":nonair,
            "source_on":True,"lamp_lit":True,"snapshot_file":path.name,"sha256":hashlib.sha256(data).hexdigest()}

def run(args,result,*,test_pin=None):
    work,argv=prepare(args,result,test_pin)
    result.update(fixture="direct-lamp-temporal",official_tick_docs=DOC_URL,
        geometry={"origin":list(ORIGIN),"margin_origin":list(CLEAR_MIN),"margin_dimensions":[48]*3,
                  "source":list(SOURCE),"lamp":list(LAMP),"scope":"direct adjacent power, single isolated lamp"},
        runs=[])
    for phase in ("temporal","restart"):
        stage={"phase":phase};result["runs"].append(stage);console=Console(argv,work,phase)
        try:
            stage.update(console.ready(args.ready_timeout));stage["ready"]=True
            if phase=="temporal":
                stage["timeline"]={}
                timeline(console,args.command_timeout,stage["timeline"])
            else:
                console.send("forceload add -16 -16 31 31");stage["settle"]=sprint(console,20,args.command_timeout)
                console.send(state_predicate([(SOURCE,POWER),(LAMP,lamp_block(True))],"MCHEADLESS_LAMP_RESTART_ON"))
                console.wait(marker("MCHEADLESS_LAMP_RESTART_ON"),args.command_timeout,"lamp_restart")
                stage["restart_predicate_verified"]=True
            console.send("save-all flush")
            console.wait(INFO+r"Saved the game\s*$",args.command_timeout,"lamp_save")
            stage["save_flush"]=True;stage["exit_code"]=console.stop(args.command_timeout)
        finally:console.cleanup()
        if test_pin is None:stage["saved_state"]=audit_saved(work,phase)
        else:stage["saved_state_skipped"]="synthetic protocol fixture has no Anvil data"
    if sys.platform=="linux":result["peak_child_rss_kib"]=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    result["status"]="pass"

def main(argv=None,*,test_pin=None):
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--jar",type=Path,required=True);p.add_argument("--work-dir",type=Path,required=True)
    p.add_argument("--expected-sha1",default=OFFICIAL_SHA1);p.add_argument("--java",default="java")
    p.add_argument("--accept-eula",action="store_true")
    p.add_argument("--ready-timeout",type=bounded_int(1,600),default=180);p.add_argument("--command-timeout",type=bounded_int(1,180),default=30)
    p.add_argument("--heap-mib",type=bounded_int(512,4096),default=1024)
    a=p.parse_args(argv);r={"schema_version":1,"status":"failed","scope":"dedicated_server_no_players_no_rendering"}
    try:run(a,r,test_pin=test_pin)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError) as e:r["error"]=str(e)[:1000]
    except KeyboardInterrupt:r["error"]="interrupted"
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
