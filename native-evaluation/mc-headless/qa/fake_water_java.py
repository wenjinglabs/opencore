#!/usr/bin/env python3
"""Fake executable only: a sparse test-state map for water console protocol."""
import sys,json,os,time
from pathlib import Path
MODE="ok"
if sys.argv[1:]==["-version"]:
    print('openjdk version "17.0.1"' if MODE=="bad_java" else 'openjdk version "21.0.1"',file=sys.stderr)
    raise SystemExit(0)
def log(t):print("[Server thread/INFO]: "+t,flush=True)
args=sys.argv[1:];jar=Path(args[args.index("-jar")+1])
assert jar.is_absolute() and jar.parent==Path.cwd() and jar.read_bytes()==b"FAKE WATER QA JAR"
assert args[-1]=="nogui" and "-Djava.awt.headless=true" in args
props=dict(x.split("=",1) for x in Path("server.properties").read_text().splitlines() if "=" in x)
assert props["server-ip"]=="127.0.0.1" and props["online-mode"]=="true" and props["server-port"]=="0"
assert props["enable-rcon"]==props["enable-query"]==props["enable-status"]=="false"
assert Path("eula.txt").read_text()=="eula=true\n"
assert "JAVA_TOOL_OPTIONS" not in os.environ and os.environ.get("HOME")==str(Path.cwd())
bootfile=Path("fake-boot.txt")
boot=int(bootfile.read_text())+1 if bootfile.exists() else 1;bootfile.write_text(str(boot))
Path("fake-pid.txt").write_text(str(os.getpid()))
save=Path("fake-water.json");blocks=json.loads(save.read_text()) if save.exists() else {}
def poskey(p):return " ".join(map(str,p))
def setblock(p,state):
    if state=="minecraft:air":blocks.pop(poskey(p),None)
    else:blocks[poskey(p)]=state
def settle():
    # Synthetic known fixture only, not a general fluid implementation.
    active=blocks.get("1 201 8")=="minecraft:water[level=0]"
    if MODE=="restart_corrupt" and boot>=4:active=True
    for x in range(1,13):
        v=x-1
        if active and v<=7:
            if MODE=="wrong_flow" and x==8:v=6
            setblock((x,201,8),f"minecraft:water[level={v}]")
        else:setblock((x,201,8),"minecraft:air")
def matches(cmd):
    w=cmd.split();i=1;checks=0
    while w[i:i+2]==["if","block"]:
        if blocks.get(" ".join(w[i+2:i+5]),"minecraft:air")!=w[i+5]:return False
        i+=6;checks+=1
    return checks>0 and w[i:i+2]==["run","say"]
log("Starting minecraft server version 1.21.8")
log('Done (0.001s)! For help, type "help"')
for line in sys.stdin:
    cmd=line.strip();w=cmd.split()
    with Path("fake-water-commands.jsonl").open("a") as f:f.write(json.dumps({"boot":boot,"command":cmd})+"\n")
    if cmd.startswith("forceload add"):log("Marked chunks to be force loaded")
    elif cmd.startswith("fill "):
        a=list(map(int,w[1:4]));b=list(map(int,w[4:7]));state=w[7]
        if state=="minecraft:air":
            for k in list(blocks):
                p=list(map(int,k.split()))
                if all(a[i]<=p[i]<=b[i] for i in range(3)):blocks.pop(k)
        else:
            for x in range(a[0],b[0]+1):
                for y in range(a[1],b[1]+1):
                    for z in range(a[2],b[2]+1):setblock((x,y,z),state)
        log("Successfully filled blocks")
    elif cmd.startswith("setblock "):
        if not (MODE=="missing_source" and w[4]=="minecraft:water[level=0]"):setblock(map(int,w[1:4]),w[4])
        log("Changed block")
    elif cmd.startswith("tick sprint "):
        settle();log("Sprint completed with 200 ticks per second, or 5.00 ms per tick")
    elif cmd.startswith("execute "):
        if matches(cmd):log("[Server] "+w[-1])
        else:log("Test failed")
    elif cmd=="save-all flush":
        save.write_text(json.dumps(blocks));log("Saved the game")
    elif cmd=="stop":
        log("Stopping server");raise SystemExit(0)
    else:log("Fake unknown command")
raise SystemExit(18)
