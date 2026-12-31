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
    cmd=[executable,"-Xms256m",f"-Xmx{args.heap_mib}m","-Djava.awt.headless=true","-jar",str(local_jar),"nogui"]
    fixture=getattr(args,"fixture","unsupported-marker")
    typed=fixture=="typed-states"
    target="minecraft:dirt" if fixture=="supported-marker" else "minecraft:emerald_block"
    result["fixture_target_block"]=target
    result["fixture"]=fixture
    if typed:
        result["fixture_expected_section_origin"]=list(TYPED_SECTION_ORIGIN)
        result["fixture_expected_states"]=[{"position":list(p),"state":b} for p,b in TYPED_STATES]
    result["runs"]=[]
    for phase in ("first","restart"):
        stage={"phase":phase};result["runs"].append(stage)
        console=Console(cmd,work,phase)
        try:
            stage.update(console.ready(args.ready_timeout));stage["ready"]=True
            console.send("forceload add 0 0 15 15")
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
        finally:console.cleanup()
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
    p.add_argument("--fixture",choices=["unsupported-marker","supported-marker","typed-states"],default="unsupported-marker",help="controlled comparison: emerald/dirt marker or 1.21.8 block property fixture")
    p.add_argument("--heap-mib",type=bounded_int(512,4096),default=1024)
    args=p.parse_args(argv);result={"schema_version":1,"status":"failed","scope":"dedicated_server_no_players_no_rendering"}
    try:run(args,result,test_pin=test_pin)
    except (Failure,OSError,ValueError,subprocess.SubprocessError) as e:result["error"]=str(e)[:1000]
    except KeyboardInterrupt:result["error"]="interrupted"
    print(json.dumps(result,ensure_ascii=False,sort_keys=True,allow_nan=False))
    return 0 if result["status"]=="pass" else 1

if __name__=="__main__":raise SystemExit(main())
