#!/usr/bin/env python3
"""Explicitly authorized, local-JAR-only Minecraft Java 1.21.8 server smoke.
Does not download Minecraft, accept a license implicitly, or test rendering.
"""
import argparse
from collections import deque
import hashlib
import json
import math
import os
from pathlib import Path
import queue
import re
import resource
import shutil
import signal
import subprocess
import sys
import threading
import time

VERSION="1.21.8"
SEED=31415926
INFO=r'^(?:\[\d{2}:\d{2}:\d{2}\]\s+)?\[Server thread/INFO\]:\s+'
START_VERSION=re.compile(INFO+r'Starting minecraft server version (1\.21\.8)\s*$')
READY=re.compile(INFO+r'Done \(([0-9]+(?:\.[0-9]+)?)s\)! For help, type "help"\s*$')
# Vanilla 1.21.8 observed format omits "an average of". Retain that older
# wording for historical synthetic protocol fixtures, not as extra evidence.
SPRINT=re.compile(INFO+r'Sprint completed with (?:an average of\s+)?([0-9]+(?:\.[0-9]+)?)\s+ticks per second,\s+or\s+([0-9]+(?:\.[0-9]+)?)\s+ms per tick\.?\s*$',re.I)
PROPS={
    "server-ip":"127.0.0.1","server-port":"0","online-mode":"true",
    "enable-rcon":"false","enable-query":"false","enable-status":"false",
    "enable-command-block":"false","max-players":"1","white-list":"true",
    "enforce-whitelist":"true","level-name":"smoke-world","level-seed":str(SEED),
    "gamemode":"survival","difficulty":"peaceful","pvp":"false",
    "view-distance":"3","simulation-distance":"3","spawn-protection":"0",
    "pause-when-empty-seconds":"-1","motd":"Disposable local smoke",
    "sync-chunk-writes":"true","allow-nether":"false",
}
EDIT="execute if block 2 100 2 minecraft:emerald_block if block 1 100 1 minecraft:stone run say MCHEADLESS_EDIT_OK"
RESTART="execute if block 2 100 2 minecraft:emerald_block if block 1 100 1 minecraft:stone run say MCHEADLESS_RESTART_OK"
# Fixed, original test arrangement in chunk (0,0), section y=96..111.
# All properties use explicit vanilla names and supporting blocks. The fixture
# exercises stable saved state, not grass/leaf simulation, fluids or circuits.
TYPED_SECTION_ORIGIN=(0,96,0)
TYPED_EXTRA_STATES=(
    ((5,100,1),"minecraft:oak_log[axis=x]"),
    ((6,100,1),"minecraft:oak_log[axis=y]"),
    ((7,100,1),"minecraft:oak_log[axis=z]"),
    ((5,100,2),"minecraft:oak_leaves[distance=1,persistent=true,waterlogged=false]"),
    ((5,100,3),"minecraft:grass_block[snowy=false]"),
    ((6,100,3),"minecraft:grass_block[snowy=true]"),
    ((6,101,3),"minecraft:snow[layers=1]"),
    ((8,100,3),"minecraft:stone"),
    ((8,101,3),"minecraft:lever[face=floor,facing=south,powered=false]"),
    ((10,100,3),"minecraft:stone"),
    ((10,101,3),"minecraft:lever[face=floor,facing=east,powered=true]"),
    ((12,100,6),"minecraft:oak_leaves[distance=7,persistent=true,waterlogged=false]"),
)
TYPED_STATES=tuple(((x,100,z),"minecraft:emerald_block" if (x,z)==(2,2) else "minecraft:stone")
                   for z in range(1,4) for x in range(1,4))+TYPED_EXTRA_STATES

def state_command(position,block):
    return "setblock "+" ".join(map(str,position))+" "+block

def state_predicate(states,token):
    return "execute "+" ".join("if block "+" ".join(map(str,p))+" "+b for p,b in states)+" run say "+token

def edit_commands(target="minecraft:emerald_block",typed=False):
    base=["fill 1 100 1 3 100 3 minecraft:stone","setblock 2 100 2 "+target]
    if typed:
        # Set supporting grass before its snow layer; the layer's update
        # makes snowy=true. Then explicitly check the final grass state.
        for p,b in TYPED_EXTRA_STATES:
            base.append(state_command(p,b if p!=(6,100,3) else "minecraft:grass_block[snowy=false]"))
    return base

# Separate private redstone fixture. Straight dry +X dust only; rows are
# three blocks apart, supported by stone. No piston, repeater, fluid, player,
# redstone machine or additional input. 15 is the last powered wire; the
# following wire(s) have power=0. Lamp settling needs >4 game ticks.
REDSTONE_LINES=((2,1),(5,4),(15,7),(16,10),(17,13)) # (wire count, z)
REDSTONE_ORIGINS=((0,96,0),(16,96,0))
REDSTONE_SETTLE_TICKS=20

def redstone_wire(power):
    return f"minecraft:redstone_wire[east=side,north=none,power={power},south=none,west=side]"

def redstone_line_states(n,z,on,*,supports=True):
    if (n,z) not in REDSTONE_LINES:raise Failure("unknown redstone fixture line")
    values=[((x,100,z),"minecraft:stone") for x in range(1,n+3)] if supports else []
    values.append(((1,101,z),"minecraft:redstone_block" if on else "minecraft:air"))
    values.extend(((x,101,z),redstone_wire(max(0,17-x) if on else 0)) for x in range(2,n+2))
    values.append(((n+2,101,z),"minecraft:redstone_lamp[lit="+("true" if on and n<=15 else "false")+"]"))
    return values

def redstone_setup():
    commands=[]
    for n,z in REDSTONE_LINES:
        commands.extend([f"fill 1 100 {z} {n+2} 100 {z} minecraft:stone",
                         state_command((n+2,101,z),"minecraft:redstone_lamp[lit=false]"),
                         f"fill 2 101 {z} {n+1} 101 {z} "+redstone_wire(0)])
    return commands

def redstone_source_commands(on):
    return [state_command((1,101,z),"minecraft:redstone_block" if on else "minecraft:air") for _,z in REDSTONE_LINES]

def canonical_state(text):
    if "[" not in text:return (text,())
    name,props=text.split("[",1)
    if not props.endswith("]"):raise Failure("invalid fixed fixture definition")
    return name,tuple(sorted(tuple(v.split("=",1)) for v in props[:-1].split(",")))

def validate_redstone_section(section,origin,on):
    # Exact full-position comparison, including untouched air and supports.
    if (type(section) is not dict or section.get("schema_version") != 1 or
        section.get("origin")!=list(origin) or section.get("dimensions")!=[16,16,16] or
        section.get("order")!="x-fastest,z-next,y-last" or section.get("properties_preserved") is not True):
        raise Failure("incorrect redstone section export header")
    palette=section.get("palette");indices=section.get("states")
    if type(palette) is not list or not palette or type(indices) is not list or len(indices)!=4096:
        raise Failure("incorrect redstone section export buffers")
    actual=[]
    for entry in palette:
        if (type(entry) is not dict or set(entry)!={"id","properties"} or type(entry["id"]) is not str or type(entry["properties"]) is not dict
            or any(type(k) is not str or type(v) is not str for k,v in entry["properties"].items())):
            raise Failure("invalid redstone exported palette state")
        actual.append((entry["id"],tuple(sorted(entry["properties"].items()))))
    expected={p:canonical_state(s) for n,z in REDSTONE_LINES for p,s in redstone_line_states(n,z,on)}
    ox,oy,oz=origin;occupied=0
    for i,j in enumerate(indices):
        if type(j) is not int or not 0<=j<len(actual):raise Failure("invalid redstone exported palette index")
        p=(ox+i%16,oy+i//256,oz+(i//16)%16)
        e=expected.get(p,("minecraft:air",()))
        if actual[j]!=e:raise Failure("saved redstone state mismatch at fixed fixture coordinate "+str(p))
        occupied+=e[0]!="minecraft:air"
    return {"origin":list(origin),"cells_verified":len(indices),"non_air_positions":occupied}

def export_redstone_stage(work,phase,on):
    # Called only after confirmed save-all flush, before any next input. Read
    # the saved Anvil state; fail closed if any position/property mismatches.
    # Snapshots are private-local, bounded, not embedded in the public report.
    from anvil_probe import export_section,ProbeError
    output=[]
    for origin in REDSTONE_ORIGINS:
        try:section=export_section(work/"smoke-world"/"region",origin)
        except ProbeError as e:raise Failure("redstone Anvil export failed: "+e.code) from None
        info=validate_redstone_section(section,origin,on)
        path=work/f"redstone-private-{phase}-x{origin[0]}-y{origin[1]}-z{origin[2]}.json"
        encoded=json.dumps(section,ensure_ascii=True,separators=(",",":")).encode("utf-8")
        if len(encoded)>512*1024:raise Failure("redstone section snapshot exceeds cap")
        fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
        with os.fdopen(fd,"wb") as f:f.write(encoded)
        info["snapshot_file"]=path.name;info["sha256"]=hashlib.sha256(encoded).hexdigest()
        output.append(info)
    return output

MAX_JAR_BYTES=256*1024*1024
OFFICIAL_SHA1="6bce4ef400e4efaa63a13d5e6f6b500be969ef81"
OFFICIAL_SIZE=57555044

class Failure(RuntimeError): pass

def sha_file(path):
    a,b=hashlib.sha1(),hashlib.sha256()
    n=0
    with path.open("rb") as f:
        while block:=f.read(1<<20):
            n+=len(block)
            if n>MAX_JAR_BYTES:raise Failure("jar exceeds size bound")
            a.update(block);b.update(block)
    return n,a.hexdigest(),b.hexdigest()

def marker(name):
    # A command echo or a diagnostic mentioning the token is not success.
    return re.compile(INFO+r'(?:\[Not Secure\]\s+)?\[Server\]\s+'+re.escape(name)+r'\s*$')

def child_env(work):
    # No ambient API keys, external agent injection, JVM flags or classpath.
    env={k:v for k,v in os.environ.items() if k in ("PATH","LANG","LC_ALL","LC_CTYPE","TZ")}
    env.update(HOME=str(work),TMPDIR=str(work))
    return env

class Console:
    def __init__(self, args, work, name):
        self.started=time.monotonic()
        self.queue=queue.Queue(maxsize=512)
        self.tail=deque(maxlen=30)
        self.closed=threading.Event()
        self.log=work/(name+".log")
        self.proc=subprocess.Popen(args,cwd=work,stdin=subprocess.PIPE,stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,text=True,encoding="utf-8",errors="replace",
            start_new_session=True,bufsize=1,env=child_env(work))
        self.reader=threading.Thread(target=self._read,daemon=True)
        self.reader.start()

    def _read(self):
        try:
            with self.log.open("w",encoding="utf-8") as log:
                logged=0
                while not self.closed.is_set():
                    line=self.proc.stdout.readline(16384)
                    if not line:break
                    if not line.endswith("\n") and len(line)==16384:
                        # Skip oversized logical lines; never accept a fragment
                        # as an authoritative marker. Keep memory/disk bounded.
                        while line and not line.endswith("\n"):
                            line=self.proc.stdout.readline(16384)
                        continue
                    n=len(line.encode("utf-8",errors="replace"))
                    if logged+n<=2*1024*1024:
                        log.write(line);log.flush();logged+=n
                    line=line.rstrip("\n")
                    self.tail.append(line[-1500:])
                    while not self.closed.is_set():
                        try:self.queue.put(line,timeout=.2);break
                        except queue.Full:continue
        finally:
            if self.proc.stdout:self.proc.stdout.close()

    def send(self, cmd):
        if self.proc.poll() is not None:raise Failure("server exited before command")
        try:
            self.proc.stdin.write(cmd+"\n");self.proc.stdin.flush()
        except (BrokenPipeError,OSError):raise Failure("console command failed")

    def wait(self, pattern, timeout, stage):
        until=time.monotonic()+timeout
        if isinstance(pattern,str):pattern=re.compile(pattern)
        while time.monotonic()<until:
            try:line=self.queue.get(timeout=min(.2,max(.001,until-time.monotonic())))
            except queue.Empty:
                if self.proc.poll() is not None and not self.reader.is_alive():
                    raise Failure(stage+": server exited before confirmation")
                continue
            m=pattern.search(line)
            if m:return m
        raise Failure(stage+": timeout awaiting confirmation")

    def ready(self, timeout):
        deadline=time.monotonic()+timeout
        v=self.wait(START_VERSION,timeout,"version")
        m=self.wait(READY,max(.05,deadline-time.monotonic()),"ready")
        return {"reported_server_version":v[1],"startup_wall_ms":round((time.monotonic()-self.started)*1000,3),
                "server_ready_reported_s":float(m[1])}

    def stop(self, timeout):
        self.send("stop")
        self.wait(INFO+r'Stopping server\s*$',timeout,"stop")
        until=time.monotonic()+timeout
        while self.proc.poll() is None and time.monotonic()<until:
            try:self.queue.get(timeout=.1)
            except queue.Empty:pass
        if self.proc.poll()!=0:raise Failure("server did not exit cleanly")
        return 0

    def cleanup(self):
        # A dedicated session is created for each subprocess. Signal only this
        # process group; descendants might survive their already-exited leader.
        self.closed.set()
        try:os.killpg(self.proc.pid,signal.SIGTERM)
        except ProcessLookupError:pass
        try:self.proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            try:os.killpg(self.proc.pid,signal.SIGKILL)
            except ProcessLookupError:pass
            self.proc.wait(timeout=5)
        if self.proc.stdin:
            try:self.proc.stdin.close()
            except (BrokenPipeError,OSError):pass
        self.reader.join(timeout=2)
        if self.reader.is_alive():
            try:os.killpg(self.proc.pid,signal.SIGKILL)
            except ProcessLookupError:pass
            self.reader.join(timeout=2)

def verify_blocks(console, command, timeout, edit, target="minecraft:emerald_block", typed=False):
    # Force-loading may not synchronously complete chunk generation. Retry
    # boundedly; on restart never change blocks before verification.
    until=time.monotonic()+timeout
    token="MCHEADLESS_EDIT_OK" if edit else "MCHEADLESS_RESTART_OK"
    while time.monotonic()<until:
        if edit:
            for cmd in edit_commands(target,typed):console.send(cmd)
        console.send(command)
        try:console.wait(marker(token),min(2,max(.05,until-time.monotonic())),"verify_"+token);return True
        except Failure:
            if console.proc.poll() is not None:raise
    raise Failure("block verification failed: "+token)

def redstone_sprint(console,ticks,timeout):
    start=time.monotonic()
    console.send(f"tick sprint {ticks}")
    m=console.wait(SPRINT,timeout,"redstone_settle_sprint")
    tps,mspt=float(m[1]),float(m[2])
    if not all(math.isfinite(v) and v>0 for v in (tps,mspt)):
        raise Failure("invalid redstone sprint report")
    return {"requested_ticks":ticks,"reported_tps":tps,"reported_mspt":mspt,
            "wall_ms":round((time.monotonic()-start)*1000,3)}

def assert_redstone_lines(console,name,on,timeout):
    lines=[]
    for n,z in REDSTONE_LINES:
        token=f"MCHEADLESS_REDSTONE_{name.upper()}_{n}_OK"
        expected=redstone_line_states(n,z,on,supports=False)
        console.send(state_predicate(expected,token))
        console.wait(marker(token),timeout,"redstone_"+name+"_"+str(n))
        lines.append({"wire_count":n,"z":z,"expected_positions_verified":len(expected),
                      "wire_power":[max(15-i,0) if on else 0 for i in range(n)],
                      "lamp_lit":on and n<=15,"predicate_verified":True})
    return lines

def redstone_phase(console,stage,phase,on,timeout,*,test_pin):
    data={"phase":phase,"source_on":on,"lines":[]}
    stage["redstone_stages"].append(data)
    if phase!="restart":
        for source_cmd in redstone_source_commands(on):console.send(source_cmd)
    data["settle"]=redstone_sprint(console,REDSTONE_SETTLE_TICKS,timeout)
    data["lines"]=assert_redstone_lines(console,phase,on,timeout)
    console.send("save-all flush")
    console.wait(INFO+r'Saved the game\s*$',timeout,"redstone_"+phase+"_save")
    data["save_flush"]=True
    if test_pin is not None:
        data["sections_skipped"]="synthetic protocol fixture has no Anvil data"
    return data


def light_sprint(console,ticks,timeout):
    start=time.monotonic()
    console.send(f"tick sprint {ticks}")
    m=console.wait(SPRINT,timeout,"block_light_settle_sprint")
    tps,mspt=float(m[1]),float(m[2])
    if not all(math.isfinite(v) and v>0 for v in (tps,mspt)):raise Failure("invalid light sprint report")
    return {"requested_ticks":ticks,"reported_tps":tps,"reported_mspt":mspt,
            "wall_ms":round((time.monotonic()-start)*1000,3)}

def light_assert(console,fixture,phase,token_name,timeout):
    console.send(state_predicate(fixture.predicate_states(phase),token_name))
    console.wait(marker(token_name),timeout,"block_light_"+phase)
    return True

def light_phase(console,stage,fixture,phase,timeout):
    # Verify preceding persisted blocks before touching the test fixture.
    if phase=="open":
        stage["preload_settle"]=light_sprint(console,40,timeout)
    elif phase in ("blocked","removed"):
        previous="open" if phase=="blocked" else "blocked"
        stage["preceding_phase_settle"]=light_sprint(console,40,timeout)
        stage["preceding_phase_verified"]=light_assert(console,fixture,previous,"MCHEADLESS_LIGHT_BEFORE_"+phase.upper()+"_OK",timeout)
    for edit_cmd in fixture.commands(phase):console.send(edit_cmd)
    data={"phase":phase,"settle":light_sprint(console,fixture.SETTLE_TICKS,timeout)}
    stage["block_light_phase"]=data
    data["blocks_verified"]=light_assert(console,fixture,phase,"MCHEADLESS_LIGHT_"+phase.upper()+"_OK",timeout)
    console.send("save-all flush")
    console.wait(INFO+r'Saved the game\s*$',timeout,"block_light_"+phase+"_save")
    data["save_flush"]=True
    return data

def run(args, result, *, test_pin=None):
    if not args.accept_eula:raise Failure("explicit --accept-eula required; no files or server started")
    if test_pin is None:
        expected_sha1,expected_size=OFFICIAL_SHA1,OFFICIAL_SIZE
    else:
        # Imported protocol fixtures only: no CLI switch to bypass official pin.
        # Synthetic evidence is visibly labeled, not reportable as a phone/server run.
        result["scope"]="synthetic_protocol_fixture"
        expected_sha1,expected_size=test_pin["sha1"],test_pin["size_bytes"]
    if args.expected_sha1!=expected_sha1 or not re.fullmatch(r"[0-9a-f]{40}",expected_sha1):
        raise Failure("SHA-1 must match the pinned server")
    jar=args.jar.resolve(strict=True)
    if not jar.is_file():raise Failure("jar is not a regular file")
    work=args.work_dir.resolve(strict=True)
    if not work.is_dir() or any(work.iterdir()):raise Failure("work-dir must be existing empty disposable directory")
    n,sha1,sha256=sha_file(jar)
    if n!=expected_size or sha1!=expected_sha1:raise Failure("jar SHA-1 or size mismatch")
    result["jar"]={"size_bytes":n,"sha1":sha1,"sha256":sha256,
        "version":VERSION if test_pin is None else "fixture","source_verification":"pinned Mojang 1.21.8 manifest digest + exact size" if test_pin is None else "synthetic fixture digest"}
    executable=shutil.which(args.java)
    if not executable:raise Failure("java not found")
    j=subprocess.run([executable,"-version"],cwd=work,env=child_env(work),capture_output=True,text=True,timeout=10,check=True)
    jv=(j.stderr+"\n"+j.stdout).strip().splitlines()
    if not jv or not re.search(r'version "21(?:\.|"|[-+])',jv[0]):raise Failure("requires Java 21")
    result["java_version"]=jv[0];result["heap_mib"]=args.heap_mib;result["seed"]=SEED
    result["settings"]={k:PROPS[k] for k in ("server-ip","server-port","online-mode","view-distance","simulation-distance","enable-rcon","enable-query")}
    # Copy exactly the verified bytes to the dedicated work directory. Recheck
    # both digests to avoid using an altered source file after verification.
    local_jar=work/"server.jar"
    shutil.copyfile(jar,local_jar)
    if sha_file(local_jar)!=(n,sha1,sha256):raise Failure("jar changed during copy")
    (work/"eula.txt").write_text("eula=true\n",encoding="utf-8")
    (work/"server.properties").write_text("".join(f"{k}={v}\n" for k,v in PROPS.items()),encoding="utf-8")
    launch_cmd=[executable,"-Xms256m",f"-Xmx{args.heap_mib}m","-Djava.awt.headless=true","-jar",str(local_jar),"nogui"]
    fixture=getattr(args,"fixture","unsupported-marker")
    typed=fixture=="typed-states"
    redstone=fixture=="redstone-lines"
    light=fixture=="block-light"
    if light:import block_light_fixture as lighting
    target="minecraft:glowstone" if light else "minecraft:redstone_block" if redstone else "minecraft:dirt" if fixture=="supported-marker" else "minecraft:emerald_block"
    result["fixture_target_block"]=target
    result["fixture"]=fixture
    if typed:
        result["fixture_expected_section_origin"]=list(TYPED_SECTION_ORIGIN)
        result["fixture_expected_states"]=[{"position":list(p),"state":b} for p,b in TYPED_STATES]
    if redstone:
        result["redstone_fixture"]={"lines":[{"wire_count":n,"z":z} for n,z in REDSTONE_LINES],
            "source_x":1,"wire_y":101,"support_y":100,"section_origins":[list(p) for p in REDSTONE_ORIGINS],
            "scope":"straight dry +X dust and lamp; settled phases only"}
    if light:
        result["block_light_fixture"]={"origin":list(lighting.ORIGIN),"margin_origin":list(lighting.CLEAR_MIN),
            "margin_dimensions":[48,48,48],"source":list(lighting.SOURCE),"wall_blocks":len(lighting.WALL),
            "settle_ticks":lighting.SETTLE_TICKS,"scope":"single isolated glowstone, opaque wall, source removal; block light only"}
    result["runs"]=[]
    phases=lighting.PHASES if light else ("powered","off","repowered","restart") if redstone else ("first","restart")
    for phase in phases:
        stage={"phase":phase};result["runs"].append(stage)
        console=Console(launch_cmd,work,phase)
        cleaned=False
        try:
            stage.update(console.ready(args.ready_timeout));stage["ready"]=True
            console.send("forceload add -16 -16 31 31" if light else "forceload add 0 0 31 15" if redstone else "forceload add 0 0 15 15")
            if light:
                data=light_phase(console,stage,lighting,phase,args.command_timeout)
                stage["blocks_verified"]=True
                stage["exit_code"]=console.stop(args.command_timeout)
                console.cleanup();cleaned=True
                if test_pin is None:
                    try:data["saved_light"]=lighting.audit_and_export(work,phase)
                    except lighting.ProbeError as e:raise Failure("block_light_closed_anvil: "+e.code) from None
                else:data["saved_light_skipped"]="synthetic protocol fixture has no Anvil light arrays"
                continue
            if redstone:
                stage["redstone_stages"]=[]
                if phase=="powered":
                    # Preload both chunks before setblock/fill.
                    stage["preload_settle"]=redstone_sprint(console,REDSTONE_SETTLE_TICKS,args.command_timeout)
                    for setup_cmd in redstone_setup():console.send(setup_cmd)
                elif phase in ("off","repowered"):
                    # Confirm saved preceding phase was loaded before changing
                    # any source. Supports are checked by the full Anvil export.
                    preceding_on=phase=="off"
                    stage["preceding_phase_settle"]=redstone_sprint(console,REDSTONE_SETTLE_TICKS,args.command_timeout)
                    stage["preceding_phase_verified"]=assert_redstone_lines(console,"before_"+phase,preceding_on,args.command_timeout)
                redstone_data=redstone_phase(console,stage,phase,phase!="off",args.command_timeout,test_pin=test_pin)
                stage["blocks_verified"]=True
                stage["exit_code"]=console.stop(args.command_timeout)
                # A live flush may leave a short Anvil tail sector. Do not
                # weaken the region parser or read a live file. Only export
                # once this boot has exited cleanly and joined its reader.
                console.cleanup();cleaned=True
                if test_pin is None:
                    redstone_data["sections"]=export_redstone_stage(work,phase,phase!="off")
                continue
            edit=phase=="first"
            token="MCHEADLESS_EDIT_OK" if edit else "MCHEADLESS_RESTART_OK"
            predicate=state_predicate(TYPED_STATES,token) if typed else (EDIT if edit else RESTART).replace("minecraft:emerald_block",target)
            stage["blocks_verified"]=verify_blocks(console,predicate,args.command_timeout,edit,target,typed)
            if typed:stage["expected_state_positions_verified"]=len(TYPED_STATES)
            if edit:
                t=time.monotonic();console.send(f"tick sprint {args.sprint_ticks}")
                m=console.wait(SPRINT,args.command_timeout,"tick_sprint")
                tps,mspt=float(m[1]),float(m[2])
                if not all(math.isfinite(x) and x>0 for x in (tps,mspt)):
                    raise Failure("invalid sprint report")
                stage["tick_sprint"]={"requested_ticks":args.sprint_ticks,"reported_tps":tps,"reported_mspt":mspt,
                    "wall_ms":round((time.monotonic()-t)*1000,3)}
                console.send("save-all flush")
                console.wait(INFO+r'Saved the game\s*$',args.command_timeout,"save_flush")
                stage["save_flush"]=True
            stage["exit_code"]=console.stop(args.command_timeout)
        finally:
            if not cleaned:console.cleanup()
    if light and test_pin is None:
        light_evidence=[r["block_light_phase"]["saved_light"] for r in result["runs"]]
        absent=[s["phase"] for s in light_evidence if not s["block_light_present"]]
        result["block_light_numeric_reference"]={"explicit_cells_verified":sum(s["explicit_cells_verified"] for s in light_evidence),
            "absent_phases":absent,"all_phases_numeric":not absent,
            "absent_arrays_are_not_measured_zero":True}
    # Linux ru_maxrss in KiB for the largest waited-for JVM child across
    # version probe and both runs, not whole-system memory or Android RSS.
    if sys.platform=="linux":
        result["peak_child_rss_kib"]=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    result["status"]="pass"

def bounded_int(lo,hi):
    def parse(s):
        v=int(s)
        if not lo<=v<=hi:raise argparse.ArgumentTypeError(f"expected {lo}..{hi}")
        return v
    return parse

def main(argv=None, *, test_pin=None):
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--jar",required=True,type=Path,help="locally verified official 1.21.8 server JAR")
    p.add_argument("--expected-sha1",default=OFFICIAL_SHA1,help="must match pinned official manifest SHA-1")
    p.add_argument("--java",default="java")
    p.add_argument("--work-dir",required=True,type=Path,help="new, empty disposable run directory; logs/world stay here")
    p.add_argument("--accept-eula",action="store_true",help="operator explicitly accepted Minecraft EULA for this server")
    p.add_argument("--ready-timeout",type=bounded_int(1,600),default=180)
    p.add_argument("--command-timeout",type=bounded_int(1,180),default=30)
    p.add_argument("--sprint-ticks",type=bounded_int(1,1200),default=200)
    p.add_argument("--fixture",choices=["unsupported-marker","supported-marker","typed-states","redstone-lines","block-light"],default="unsupported-marker",help="controlled comparison: marker, block properties, straight redstone or saved block-light phases")
    p.add_argument("--heap-mib",type=bounded_int(512,4096),default=1024)
    args=p.parse_args(argv);result={"schema_version":1,"status":"failed","scope":"dedicated_server_no_players_no_rendering"}
    try:run(args,result,test_pin=test_pin)
    except (Failure,OSError,ValueError,subprocess.SubprocessError) as e:result["error"]=str(e)[:1000]
    except KeyboardInterrupt:result["error"]="interrupted"
    print(json.dumps(result,ensure_ascii=False,sort_keys=True,allow_nan=False))
    return 0 if result["status"]=="pass" else 1

if __name__=="__main__":raise SystemExit(main())
