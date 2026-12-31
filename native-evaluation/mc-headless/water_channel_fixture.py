#!/usr/bin/env python3
"""Isolated pinned vanilla 1.21.8 closed-world straight water channel reference.

Separate from the shared smoke runner: reuses its pinned-artifact, console,
timeout and restricted child-environment helpers without modifying that runner.
No downloads, client assets, sky-light interpretation, networking or public
world export. All actual state evidence is read after clean process exit.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import resource
import shutil
import subprocess
import sys
import time

from anvil_probe import ProbeError,read_region,parse_chunk,export_section
from mc_server import (OFFICIAL_SHA1,OFFICIAL_SIZE,VERSION,SEED,INFO,SPRINT,PROPS,
    Failure,Console,child_env,marker,bounded_int,sha_file,state_predicate)

ORIGIN=(0,192,0)
CLEAR_MIN=(-16,176,-16)
CLEAR_MAX=(31,223,31)
CHANNEL=tuple((x,201,8) for x in range(1,13))
SOURCE=CHANNEL[0]
FLOOR=tuple((x,200,z) for z in range(7,10) for x in range(14))
SIDES=tuple((x,201,z) for z in (7,9) for x in range(14))
CAPS=((0,201,8),(13,201,8))
STONE_CELLS=FLOOR+SIDES+CAPS
PHASES=("flowing","restart_flowing","removed","restart_removed")
SETTLE_TICKS=240
AIR="minecraft:air";STONE="minecraft:stone";WATER="minecraft:water"
def need(ok,why):
    if not ok:raise Failure(why)

def active(phase):
    need(phase in PHASES,"unknown water fixture phase")
    return phase in ("flowing","restart_flowing")

def expected_channel(phase):
    # Hypothesis, verified after a real save. Not inferred from block ID.
    return [i if active(phase) and i<=7 else None for i in range(len(CHANNEL))]

def block_string(level):
    return AIR if level is None else f"{WATER}[level={level}]"

def edits(phase):
    need(phase in PHASES,"unknown water fixture phase")
    if phase=="flowing":
        return [f"fill -16 {y} -16 31 {y+7} 31 minecraft:air" for y in range(176,224,8)]+[
            "fill 0 200 7 13 200 9 minecraft:stone",
            "fill 0 201 7 13 201 7 minecraft:stone",
            "fill 0 201 9 13 201 9 minecraft:stone",
            "setblock 0 201 8 minecraft:stone","setblock 13 201 8 minecraft:stone",
            "setblock 1 201 8 minecraft:water[level=0]"]
    if phase=="removed":return ["setblock 1 201 8 minecraft:air"]
    return [] # read-only restarts

def predicate(phase,token):
    # Full channel levels and representative supports/caps; the post-close
    # margin audit verifies every support, wall, outside-air and fluid cell.
    controls=[((0,200,7),STONE),((13,200,9),STONE),((0,201,8),STONE),
              ((13,201,8),STONE),((6,201,7),STONE),((6,201,9),STONE)]
    return state_predicate(controls+[(p,block_string(v)) for p,v in zip(CHANNEL,expected_channel(phase))],token)

def canonical_entry(entry):
    if type(entry)is not dict or set(entry)!={"id","properties"} or type(entry["id"])is not str or type(entry["properties"])is not dict:
        raise Failure("malformed fixture block-state entry")
    return entry["id"],entry["properties"]

def observed_level(entry):
    ident,props=canonical_entry(entry)
    if ident==AIR:
        need(props=={},"unexpected properties on channel air")
        return None
    need(ident==WATER and set(props)=={"level"},"unexpected channel block or water properties")
    text=props["level"]
    need(type(text)is str and re.fullmatch(r"(?:[0-9]|1[0-5])",text) is not None,"invalid stored water level")
    return int(text)

def verify_margin(region):
    """Audit the complete 48³ controlled volume. No missing-section-as-air."""
    stone_set=set(STONE_CELLS);channel_set=set(CHANNEL)
    need(len(stone_set)==72 and len(channel_set)==12 and not (stone_set&channel_set),"invalid fixed water geometry")
    observed={};cells=outside_nonair=0
    for cz in range(-1,2):
        for cx in range(-1,2):
            path=Path(region)/f"r.{cx//32}.{cz//32}.mca"
            parts=parse_chunk(read_region(path,cx,cz),cx,cz)
            for sy in range(11,14):
                data=parts.get(sy);need(data is not None,"missing water margin block-state section")
                for i in range(4096):
                    pos=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16)
                    entry=data.entries[data.index_at(i)]
                    if pos in channel_set:
                        observed[pos]=observed_level(entry)
                    else:
                        ident,props=canonical_entry(entry)
                        want=STONE if pos in stone_set else AIR
                        # No fluid outside the channel, no hole in supports,
                        # no unwanted structure/fluids or hidden source.
                        if ident!=want or props!={}:
                            raise Failure("unexpected block outside channel at fixed fixture coordinate "+str(pos))
                        outside_nonair+=want==STONE
                    cells+=1
    need(cells==48**3 and outside_nonair==72 and len(observed)==12,"incomplete water margin verification")
    return [observed[p] for p in CHANNEL],cells,outside_nonair

def validate_target(section,levels):
    need(type(section)is dict and set(section)=={"schema_version","origin","dimensions","order","palette","states","properties_preserved"},"unexpected section export fields")
    need(type(section["schema_version"])is int and section["schema_version"]==1 and section["origin"]==list(ORIGIN) and section["dimensions"]==[16]*3 and section["order"]=="x-fastest,z-next,y-last" and section["properties_preserved"] is True,"incorrect section export metadata")
    pal=section["palette"];idx=section["states"]
    need(type(pal)is list and 1<=len(pal)<=4096 and type(idx)is list and len(idx)==4096,"incorrect section export buffers")
    channel=dict(zip(CHANNEL,levels));stone_set=set(STONE_CELLS)
    for i,j in enumerate(idx):
        need(type(j)is int and 0<=j<len(pal),"incorrect exported palette index")
        pos=(ORIGIN[0]+i%16,ORIGIN[1]+i//256,ORIGIN[2]+(i//16)%16)
        if pos in channel:
            need(observed_level(pal[j])==channel[pos],"target export/margin channel mismatch")
        else:
            ident,props=canonical_entry(pal[j])
            need(ident==(STONE if pos in stone_set else AIR) and props=={},"target export/margin outside-state mismatch")
    return len(idx)

def read_and_export(work,phase):
    # Called only after verified save, clean exit and console cleanup.
    region=Path(work)/"smoke-world"/"region"
    try:
        levels,cells,stone=verify_margin(region)
        section=export_section(region,ORIGIN)
    except ProbeError as e:raise Failure("water Anvil export failed: "+e.code) from None
    target=validate_target(section,levels)
    expected=expected_channel(phase)
    mismatches=sum(a!=b for a,b in zip(levels,expected))
    # If actual horizontal flow differs from the hypothesis, retain observed
    # private section and the explicit mismatching levels; no fake success.
    path=Path(work)/f"water-private-{phase}-x0-y192-z0.json"
    encoded=json.dumps(section,ensure_ascii=True,separators=(",",":")).encode("utf-8")
    need(len(encoded)<=512*1024,"water section export exceeds cap")
    fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,"wb") as handle:handle.write(encoded)
    return {"phase":phase,"margin_origin":list(CLEAR_MIN),"margin_dimensions":[48]*3,
        "margin_block_cells_verified":cells,"outside_channel_stone":stone,
        "outside_channel_fluid":0,"holes_or_other_blocks":0,
        "target_origin":list(ORIGIN),"target_cells_verified":target,
        "channel_positions":[list(p) for p in CHANNEL],
        "observed_levels":levels,"expected_levels":expected,"level_mismatches":mismatches,
        "source_cells":sum(l==0 for l in levels),"flowing_cells":sum(l is not None and l!=0 for l in levels),
        "falling_levels":sum(l is not None and l>=8 for l in levels),
        "dry_channel_cells":sum(l is None for l in levels),"comparison":"exact" if mismatches==0 else "observed_differs",
        "snapshot_file":path.name,"sha256":hashlib.sha256(encoded).hexdigest()}

def sprint(console,ticks,timeout):
    t=time.monotonic()
    console.send(f"tick sprint {ticks}")
    m=console.wait(SPRINT,timeout,"water_settle_sprint")
    tps,mspt=float(m[1]),float(m[2])
    need(all(math.isfinite(v) and v>0 for v in (tps,mspt)),"invalid water sprint report")
    return {"requested_ticks":ticks,"reported_tps":tps,"reported_mspt":mspt,
            "wall_ms":round((time.monotonic()-t)*1000,3)}

def observe_predicate(console,phase,timeout,token):
    console.send(predicate(phase,token))
    console.wait(marker(token),timeout,"water_"+phase+"_predicate")

def prepare(args,result,test_pin):
    need(args.accept_eula,"explicit --accept-eula required; no files or process started")
    if test_pin is None:expected_sha1,expected_size=OFFICIAL_SHA1,OFFICIAL_SIZE
    else:
        result["scope"]="synthetic_protocol_fixture"
        expected_sha1,expected_size=test_pin["sha1"],test_pin["size_bytes"]
    need(args.expected_sha1==expected_sha1 and re.fullmatch(r"[0-9a-f]{40}",expected_sha1),"SHA-1 must match the pinned server")
    jar=args.jar.resolve(strict=True);work=args.work_dir.resolve(strict=True)
    need(jar.is_file(),"jar is not a regular file")
    need(work.is_dir() and not any(work.iterdir()),"work-dir must be existing empty disposable directory")
    n,h1,h256=sha_file(jar);need(n==expected_size and h1==expected_sha1,"jar SHA-1 or size mismatch")
    executable=shutil.which(args.java);need(executable,"java not found")
    j=subprocess.run([executable,"-version"],cwd=work,env=child_env(work),capture_output=True,text=True,timeout=10,check=True)
    ver=(j.stderr+"\n"+j.stdout).strip().splitlines()
    need(ver and re.search(r'version "21(?:\.|"|[-+])',ver[0]),"requires Java 21")
    result["jar"]={"version":VERSION if test_pin is None else "fixture","size_bytes":n,"sha1":h1,"sha256":h256,
                   "source_verification":"pinned Mojang 1.21.8 manifest digest + exact size" if test_pin is None else "synthetic fixture digest"}
    result["java_version"]=ver[0];result["seed"]=SEED;result["heap_mib"]=args.heap_mib
    result["settings"]={k:PROPS[k] for k in ("server-ip","server-port","online-mode","enable-rcon","enable-query","enable-status","white-list","enforce-whitelist")}
    local_jar=work/"server.jar";shutil.copyfile(jar,local_jar)
    need(sha_file(local_jar)==(n,h1,h256),"jar changed during copy")
    (work/"eula.txt").write_text("eula=true\n",encoding="utf-8")
    (work/"server.properties").write_text("".join(f"{k}={v}\n" for k,v in PROPS.items()),encoding="utf-8")
    argv=[executable,"-Xms256m",f"-Xmx{args.heap_mib}m","-Djava.awt.headless=true","-jar",str(local_jar),"nogui"]
    return work,argv

def run(args,result,*,test_pin=None):
    work,argv=prepare(args,result,test_pin)
    result["fixture"]="water-channel"
    result["geometry"]={"origin":list(ORIGIN),"margin_origin":list(CLEAR_MIN),"margin_dimensions":[48]*3,
        "channel":[list(p) for p in CHANNEL],"stone_support_and_wall_cells":72,
        "source":list(SOURCE),"settle_ticks":SETTLE_TICKS,"scope":"one source, enclosed flat +X water channel"}
    result["runs"]=[]
    for phase in PHASES:
        stage={"phase":phase};result["runs"].append(stage);console=Console(argv,work,phase)
        try:
            stage.update(console.ready(args.ready_timeout));stage["ready"]=True
            console.send("forceload add -16 -16 31 31")
            if phase=="flowing":
                stage["preload_settle"]=sprint(console,40,args.command_timeout)
            elif phase=="removed":
                # Confirm already persisted flowing state before source removal.
                stage["preceding_flow_settle"]=sprint(console,40,args.command_timeout)
                observe_predicate(console,"restart_flowing",args.command_timeout,"MCHEADLESS_WATER_BEFORE_REMOVED_OK")
                stage["preceding_flow_verified"]=True
            for cmd in edits(phase):console.send(cmd)
            stage["settle"]=sprint(console,SETTLE_TICKS,args.command_timeout)
            try:
                observe_predicate(console,phase,args.command_timeout,"MCHEADLESS_WATER_"+phase.upper()+"_OK")
                stage["predicate_verified"]=True
            except Failure as e:
                if console.proc.poll() is not None:raise
                # Preserve observed mismatch for investigation, not as a pass.
                stage["predicate_verified"]=False;stage["predicate_error"]=str(e)[:160]
            console.send("save-all flush")
            console.wait(INFO+r'Saved the game\s*$',args.command_timeout,"water_"+phase+"_save")
            stage["save_flush"]=True;stage["exit_code"]=console.stop(args.command_timeout)
        finally:console.cleanup()
        # Read only the closed, synchronized region sectors. No live read.
        if test_pin is None:
            stage["saved_water"]=read_and_export(work,phase)
            need(stage["saved_water"]["level_mismatches"]==0,"observed real water levels differ from fixed fixture expectation")
        else:stage["saved_water_skipped"]="synthetic protocol fixture has no Anvil data"
        need(stage["predicate_verified"],"water exact predicate not confirmed")
    if sys.platform=="linux":result["peak_child_rss_kib"]=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    result["status"]="pass"

def main(argv=None,*,test_pin=None):
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--jar",type=Path,required=True)
    p.add_argument("--work-dir",type=Path,required=True)
    p.add_argument("--expected-sha1",default=OFFICIAL_SHA1)
    p.add_argument("--java",default="java")
    p.add_argument("--accept-eula",action="store_true")
    p.add_argument("--ready-timeout",type=bounded_int(1,600),default=180)
    p.add_argument("--command-timeout",type=bounded_int(1,180),default=60)
    p.add_argument("--heap-mib",type=bounded_int(512,4096),default=1024)
    a=p.parse_args(argv);r={"schema_version":1,"status":"failed","scope":"dedicated_server_no_players_no_rendering"}
    try:run(a,r,test_pin=test_pin)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError) as e:r["error"]=str(e)[:1000]
    except KeyboardInterrupt:r["error"]="interrupted"
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
