#!/usr/bin/env python3
"""Synthetic hopper protocol only. No official code, game resources or physics."""
import json,os,sys
from pathlib import Path
MODE='ok'
if sys.argv[1:]==['-version']:
    print('openjdk version "21.0.1"',file=sys.stderr);raise SystemExit(0)
args=sys.argv[1:];jar=Path(args[args.index('-jar')+1]);assert jar.is_absolute()and jar.parent==Path.cwd()and jar.read_bytes()==b'FAKE HOPPER QA JAR';assert args[-1]=='nogui'and '-Djava.awt.headless=true'in args
props=dict(x.split('=',1)for x in Path('server.properties').read_text().splitlines()if '='in x);assert props['server-ip']=='127.0.0.1'and props['online-mode']=='true'and Path('eula.txt').read_text()=='eula=true\n';assert 'JAVA_TOOL_OPTIONS'not in os.environ

def log(s):print('[Server thread/INFO]: '+s,flush=True)
bootfile=Path('fake-boot.txt');boot=int(bootfile.read_text())+1 if bootfile.exists()else 1;bootfile.write_text(str(boot));Path('fake-pid.txt').write_text(str(os.getpid()))
save=Path('fake-hopper-save.json');data=json.loads(save.read_text())if save.exists()else {'tick':0,'blocks':{},'hopper':0,'chest':0,'cooldown':0};tick=data['tick'];blocks=data['blocks'];hopper=data['hopper'];chest=data['chest'];cd=data['cooldown'];frozen=False;inserted=False;reads=0
HP='8 201 8';CP='9 201 8';AIR='minecraft:air'
if MODE=='wrong_restart'and boot>1:chest=3

def advance(n):
    global tick,hopper,chest,cd
    for _ in range(n):
        tick+=1
        if cd>0:cd-=1
        if hopper and cd==0:
            moved=2 if MODE=='multi_transfer' else 1;hopper-=moved;chest+=moved if MODE!='item_loss'else 0;cd=8

def matches(cmd):
    w=cmd.split();i=1
    while w[i:i+2]==['if','block']:
        if blocks.get(' '.join(w[i+2:i+5]),AIR)!=w[i+5]:return False
        i+=6
    return w[i:i+2]==['run','say']

def snbt(n):return '[]'if n==0 else '[{Slot: 0b, count: '+str(n)+', id: "minecraft:stone"}]'
log('Starting minecraft server version 1.21.8');log('Done (0.001s)! For help, type "help"')
for line in sys.stdin:
    cmd=line.strip();w=cmd.split()
    with Path('fake-hopper-commands.jsonl').open('a')as f:f.write(json.dumps({'boot':boot,'command':cmd})+'\n')
    if cmd.startswith('forceload add'):log('Marked 9 chunks in minecraft:overworld from [-1, -1] to [1, 1] to be force loaded')
    elif cmd.startswith('fill '):blocks.clear();log('No blocks were filled')
    elif cmd.startswith('setblock '):blocks[' '.join(w[1:4])]=w[4];log('Changed the block at '+', '.join(w[1:4]))
    elif cmd.startswith('item replace block '):
        if MODE!='no_insert':hopper=4
        inserted=True
        if MODE=='insert_clock_jump':tick+=1
        log('Replaced item')
    elif cmd.startswith('data get block '):
        p=' '.join(w[3:6]);field=w[-1]
        if field=='Items':
            n=hopper if p==HP else chest;value=snbt(n)
            if p==HP and inserted:
                if MODE=='bad_snbt':value='[{Slot: 0, count: 4, id: "minecraft:stone"}]'
                if MODE=='duplicate_field':value='[{Slot: 0b, count: 4, count: 4, id: "minecraft:stone"}]'
                if MODE=='changed_recheck':reads+=1;value=snbt(n if reads%2 else n-1)
        elif field=='TransferCooldown':value=str(cd)if MODE!='bad_cooldown'else '0b'
        else:value='unrecognized'
        log(', '.join(w[3:6])+' has the following block data: '+value)
    elif cmd.startswith('execute if block '):
        if matches(cmd):log('[Server] '+w[-1])
        else:log('Test failed')
    elif cmd.startswith('tick sprint '):advance(int(w[-1]));log('Sprint completed with 200 ticks per second, or 5.00 ms per tick')
    elif cmd=='tick freeze':frozen=True;log('The game is frozen')
    elif cmd=='tick unfreeze':frozen=False;log('The game is running normally')
    elif cmd=='tick step 1t':
        if not frozen:log('Wrong step state')
        else:log('Stepping 1 tick(s)');advance(2 if MODE=='step_jump'else 1)
    elif cmd=='time query gametime':
        if MODE=='clock_leak'and frozen:advance(1)
        log('The time is '+str(tick))
    elif cmd.startswith('say '):log('[Server] '+cmd[4:])
    elif cmd=='save-all flush':save.write_text(json.dumps({'tick':tick,'blocks':blocks,'hopper':hopper,'chest':chest,'cooldown':cd}));log('Saved the game')
    elif cmd=='stop':log('Stopping server');raise SystemExit(0)
    else:log('Fake unsupported command')
raise SystemExit(18)
