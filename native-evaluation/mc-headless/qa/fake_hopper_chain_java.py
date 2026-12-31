#!/usr/bin/env python3
"""Synthetic chain protocol with deliberately non-vanilla same-tick transfers."""
import json,os,sys
from pathlib import Path
MODE='ok'
if sys.argv[1:]==['-version']:
    print('openjdk version "21.0.1"',file=sys.stderr);raise SystemExit(0)
args=sys.argv[1:];jar=Path(args[args.index('-jar')+1]);assert jar.is_absolute()and jar.parent==Path.cwd()and jar.read_bytes()==b'FAKE CHAIN QA JAR';assert args[-1]=='nogui'and '-Djava.awt.headless=true'in args
props=dict(x.split('=',1)for x in Path('server.properties').read_text().splitlines()if '='in x);assert props['server-ip']=='127.0.0.1'and props['online-mode']=='true'and Path('eula.txt').read_text()=='eula=true\n';assert 'JAVA_TOOL_OPTIONS'not in os.environ

def log(s):print('[Server thread/INFO]: '+s,flush=True)
bootfile=Path('fake-boot.txt');boot=int(bootfile.read_text())+1 if bootfile.exists()else 1;bootfile.write_text(str(boot));Path('fake-pid.txt').write_text(str(os.getpid()))
save=Path('fake-chain-save.json');s=json.loads(save.read_text())if save.exists()else {'tick':0,'blocks':{},'a':0,'b':0,'c':0,'ac':0,'bc':0};tick=s['tick'];blocks=s['blocks'];a=s['a'];b=s['b'];c=s['c'];ac=s['ac'];bc=s['bc'];frozen=False;inserted=False;reads=0
A='8 201 8';B='9 201 8';C='10 201 8';AIR='minecraft:air'
if MODE=='wrong_restart'and boot>1:c=3

def advance(n):
    global tick,a,b,c,ac,bc
    for _ in range(n):
        tick+=1;ac=max(0,ac-1);bc=max(0,bc-1)
        if a and ac==0:
            moved=2 if MODE=='multi_edge'else 1;a-=moved;b+=moved;ac=4
        if b and bc==0:
            b-=1;c+=0 if MODE=='loss'else 1;bc=4

def snbt(n):return '[]'if n==0 else '[{Slot: 0b, count: '+str(n)+', id: "minecraft:stone"}]'
def matches(cmd):
    w=cmd.split();i=1
    while w[i:i+2]==['if','block']:
        if blocks.get(' '.join(w[i+2:i+5]),AIR)!=w[i+5]:return False
        i+=6
    return w[i:i+2]==['run','say']
log('Starting minecraft server version 1.21.8');log('Done (0.001s)! For help, type "help"')
for line in sys.stdin:
    cmd=line.strip();w=cmd.split()
    with Path('fake-chain-commands.jsonl').open('a')as f:f.write(json.dumps({'boot':boot,'command':cmd})+'\n')
    if cmd.startswith('forceload add'):log('Marked 9 chunks in minecraft:overworld from [-1, -1] to [1, 1] to be force loaded')
    elif cmd.startswith('fill '):blocks.clear();log('No blocks were filled')
    elif cmd.startswith('setblock '):blocks[' '.join(w[1:4])]=w[4];log('Changed the block at '+', '.join(w[1:4]))
    elif cmd.startswith('item replace block '):
        if MODE!='no_insert':a=4
        inserted=True
        if MODE=='insert_clock_jump':tick+=1
        log('Item replaced')
    elif cmd.startswith('data get block '):
        p=' '.join(w[3:6]);field=w[-1]
        if field=='Items':
            value=snbt({A:a,B:b,C:c}[p])
            if p==B and inserted and MODE=='bad_snbt':value='[{count: 1, Slot: 0, id: "minecraft:stone"}]'
        elif field=='TransferCooldown':
            value=str(ac if p==A else bc)
            if MODE=='bad_cooldown':value+='b'
            if MODE=='changed_recheck'and inserted and p==B:reads+=1;value=str(bc+reads%2)
        else:value='unsupported'
        log(', '.join(w[3:6])+' has the following block data: '+value)
    elif cmd.startswith('execute if block '):
        if MODE!='wrong_controls'and matches(cmd):log('[Server] '+w[-1])
        else:log('Test failed')
    elif cmd.startswith('tick sprint '):advance(int(w[-1]));log('Sprint completed with 200 ticks per second, or 5.00 ms per tick')
    elif cmd=='tick freeze':frozen=True;log('The game is frozen')
    elif cmd=='tick unfreeze':frozen=False;log('The game is running normally')
    elif cmd=='tick step 1t':log('Stepping 1 tick(s)');advance(2 if MODE=='step_jump'else 1)
    elif cmd=='time query gametime':
        if MODE=='clock_leak'and frozen:advance(1)
        log('The time is '+str(tick))
    elif cmd.startswith('say '):log('[Server] '+cmd[4:])
    elif cmd=='save-all flush':save.write_text(json.dumps({'tick':tick,'blocks':blocks,'a':a,'b':b,'c':c,'ac':ac,'bc':bc}));log('Saved the game')
    elif cmd=='stop':log('Stopping server');raise SystemExit(0)
    else:log('Fake unsupported command')
raise SystemExit(18)
