#!/usr/bin/env python3
"""Synthetic direct-lamp tick protocol fixture only: no Java/JAR/network use."""
import sys,json,os
from pathlib import Path
MODE="ok"
if sys.argv[1:]==["-version"]:
    print('openjdk version "21.0.1"',file=sys.stderr);raise SystemExit(0)
args=sys.argv[1:];jar=Path(args[args.index("-jar")+1])
assert jar.is_absolute() and jar.parent==Path.cwd() and jar.read_bytes()==b"FAKE LAMP QA JAR"
assert args[-1]=="nogui" and '-Djava.awt.headless=true' in args
props=dict(x.split("=",1) for x in Path("server.properties").read_text().splitlines() if "=" in x)
assert props["server-ip"]=="127.0.0.1" and props["online-mode"]=="true"
assert Path("eula.txt").read_text()=="eula=true\n"
assert "JAVA_TOOL_OPTIONS" not in os.environ and os.environ["HOME"]==str(Path.cwd())
def log(t):print("[Server thread/INFO]: "+t,flush=True)
bootfile=Path("fake-boot.txt");boot=int(bootfile.read_text())+1 if bootfile.exists() else 1;bootfile.write_text(str(boot))
Path("fake-pid.txt").write_text(str(os.getpid()))
save=Path("fake-lamp.json");state=json.loads(save.read_text()) if save.exists() else {"tick":0,"blocks":{}}
tick=state["tick"];blocks=state["blocks"];frozen=False;pending=None
SRC="8 200 8";LAMP="9 200 8"
POWER="minecraft:redstone_block";AIR="minecraft:air"
def lamp(lit):return "minecraft:redstone_lamp[lit="+str(lit).lower()+"]"
def set_source(on):
    global pending,tick
    if on:
        blocks[SRC]=POWER
        if LAMP in blocks:blocks[LAMP]=lamp(True)
    else:
        blocks.pop(SRC,None)
        pending=tick+4
    if MODE=="source_clock_jump" and frozen:tick+=1
def advance(n):
    global tick,pending
    for _ in range(n):
        tick+=1
        if pending is not None and tick>=pending:
            if blocks.get(SRC)!=POWER or MODE=="wrong_cancel":blocks[LAMP]=lamp(False)
            pending=None
def matches(cmd):
    words=cmd.split();i=1
    while words[i:i+2]==["if","block"]:
        if blocks.get(" ".join(words[i+2:i+5]),AIR)!=words[i+5]:return False
        i+=6
    return words[i:i+2]==["run","say"]
if MODE=="wrong_restart" and boot>1:blocks[LAMP]=lamp(False)
log("Starting minecraft server version 1.21.8")
log('Done (0.001s)! For help, type "help"')
for line in sys.stdin:
    cmd=line.strip();w=cmd.split()
    with Path("fake-lamp-commands.jsonl").open("a") as f:f.write(json.dumps({"boot":boot,"command":cmd})+"\n")
    if cmd.startswith("forceload add"):log("Marked chunks to be force loaded")
    elif cmd.startswith("fill "):
        # Only initial clear; no synthetic world beyond known fixture cells.
        blocks.clear();log("No blocks were filled")
    elif cmd.startswith("setblock "):
        p=" ".join(w[1:4]);material=w[4]
        if p==SRC:set_source(material==POWER)
        else:blocks[p]=material
        log("Changed the block at "+", ".join(w[1:4]))
    elif cmd.startswith("tick sprint "):
        advance(int(w[-1]));log("Sprint completed with 200 ticks per second, or 5.00 ms per tick")
    elif cmd=="tick freeze":
        frozen=True;log("The game is frozen")
    elif cmd=="tick unfreeze":
        frozen=False;log("The game is running normally")
    elif cmd=="tick step 1t":
        if not frozen:log("Wrong step state")
        else:
            log("Stepping 1 tick(s)")
            advance(2 if MODE=="step_jump" else 1)
    elif cmd=="time query gametime":
        if MODE=="freeze_leak" and frozen:advance(1)
        log("The time is "+str(tick))
    elif cmd.startswith("execute "):
        token=w[-1]
        badsample="MCHEADLESS_LAMP_REMOVE_0_" in token and token.endswith(("LIT","UNLIT"))
        if MODE=="dual_marker" and badsample:log("[Server] "+token)
        elif MODE=="missing_marker" and badsample:log("Test failed")
        elif matches(cmd):log("[Server] "+token)
        else:log("Test failed")
    elif cmd.startswith("say "):log("[Server] "+cmd[4:])
    elif cmd=="save-all flush":
        save.write_text(json.dumps({"tick":tick,"blocks":blocks}));log("Saved the game")
    elif cmd=="stop":
        log("Stopping server");raise SystemExit(0)
    else:log("Fake unsupported command")
raise SystemExit(18)
