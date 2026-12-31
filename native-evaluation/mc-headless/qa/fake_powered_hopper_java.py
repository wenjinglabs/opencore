#!/usr/bin/env python3
"""Synthetic powered-hopper protocol with authored four-tick cadence."""
import json,os,sys
from pathlib import Path
MODE='ok'
if sys.argv[1:]==['-version']:
    print('openjdk version "21.0.1"',file=sys.stderr);raise SystemExit(0)
args=sys.argv[1:];jar=Path(args[args.index('-jar')+1]);assert jar.is_absolute()and jar.parent==Path.cwd()and jar.read_bytes()==b'FAKE POWERED HOPPER QA JAR';assert args[-1]=='nogui'and '-Djava.awt.headless=true'in args
props=dict(x.split('=',1)for x in Path('server.properties').read_text().splitlines()if '='in x);assert props['server-ip']=='127.0.0.1'and props['online-mode']=='true'and Path('eula.txt').read_text()=='eula=true\n';assert 'JAVA_TOOL_OPTIONS'not in os.environ

def log(s):print('[Server thread/INFO]: '+s,flush=True)
bootfile=Path('fake-boot.txt');boot=int(bootfile.read_text())+1 if bootfile.exists()else 1;bootfile.write_text(str(boot));Path('fake-pid.txt').write_text(str(os.getpid()))
save=Path('fake-powered-save.json');s=json.loads(save.read_text())if save.exists()else {'tick':0,'blocks':{},'h':0,'c':0,'cd':0};tick=s['tick'];blocks=s['blocks'];h=s['h'];c=s['c'];cd=s['cd'];powered=False;resumed=False;frozen=False;inserted=False;reads=0
HP='8 201 8';CP='9 201 8';POWER='7 201 8';AIR='minecraft:air'
if MODE=='wrong_restart'and boot>1:c=3

def update():
    if HP in blocks:blocks[HP]='minecraft:hopper[enabled='+str(not powered or MODE=='power_no_disable').lower()+',facing=east]'

def advance(n):
    global tick,h,c,cd
    for _ in range(n):
        tick+=1
        if not(powered and MODE=='cooldown_not_expire'):cd=max(0,cd-1)
        if h and cd==0 and (not powered or MODE=='locked_move')and not(resumed and MODE=='no_resume'):
            h-=1;c+=0 if MODE=='loss'else 1;cd=4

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
    with Path('fake-powered-commands.jsonl').open('a')as f:f.write(json.dumps({'boot':boot,'command':cmd})+'\n')
    if cmd.startswith('forceload add'):log('Marked 9 chunks in minecraft:overworld from [-1, -1] to [1, 1] to be force loaded')
    elif cmd.startswith('fill '):blocks.clear();log('No blocks were filled')
    elif cmd.startswith('setblock '):
        p=' '.join(w[1:4]);block=w[4];blocks[p]=block
        if p==POWER:
            powered=block!='minecraft:air';resumed=not powered;update()
            if MODE=='toggle_clock_jump':tick+=1
        log('Changed the block at '+', '.join(w[1:4]))
    elif cmd.startswith('item replace block '):
        if MODE!='no_insert':h=4
        inserted=True;log('Item replaced')
    elif cmd.startswith('data get block '):
        p=' '.join(w[3:6]);field=w[-1]
        if field=='Items':
            v=snbt(h if p==HP else c)
            if MODE=='bad_snbt'and powered:v='[{Slot: 0, count: 3, id: "minecraft:stone"}]'
        elif field=='TransferCooldown':
            v=str(cd)
            if MODE=='bad_cooldown'and powered:v+='b'
            if MODE=='changed_recheck'and powered:reads+=1;v=str(cd+reads%2)
        else:v='unsupported'
        log(', '.join(w[3:6])+' has the following block data: '+v)
    elif cmd.startswith('execute if block '):
        if matches(cmd):log('[Server] '+w[-1])
        else:log('Test failed')
    elif cmd.startswith('tick sprint '):advance(int(w[-1]));log('Sprint completed with 200 ticks per second, or 5.00 ms per tick')
    elif cmd=='tick freeze':frozen=True;log('The game is frozen')
    elif cmd=='tick unfreeze':frozen=False;log('The game is running normally')
    elif cmd=='tick step 1t':log('Stepping 1 tick(s)');advance(2 if MODE=='step_jump'else 1)
    elif cmd=='time query gametime':
        if MODE=='clock_leak'and frozen:advance(1)
        log('The time is '+str(tick))
    elif cmd.startswith('say '):log('[Server] '+cmd[4:])
    elif cmd=='save-all flush':save.write_text(json.dumps({'tick':tick,'blocks':blocks,'h':h,'c':c,'cd':cd}));log('Saved the game')
    elif cmd=='stop':log('Stopping server');raise SystemExit(0)
    else:log('Fake unsupported command')
raise SystemExit(18)
