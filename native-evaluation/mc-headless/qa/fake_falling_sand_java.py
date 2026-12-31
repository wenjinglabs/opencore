#!/usr/bin/env python3
"""Synthetic falling-sand protocol fixture, not vanilla physics or game data."""
import json,os,sys
from pathlib import Path
MODE='ok'
if sys.argv[1:]==['-version']:
    print('openjdk version "21.0.1"',file=sys.stderr);raise SystemExit(0)
argv=sys.argv[1:];jar=Path(argv[argv.index('-jar')+1]);assert jar.is_absolute() and jar.parent==Path.cwd() and jar.read_bytes()==b'FAKE FALL QA JAR'
assert argv[-1]=='nogui' and '-Djava.awt.headless=true' in argv
props=dict(s.split('=',1) for s in Path('server.properties').read_text().splitlines() if '=' in s)
assert props['server-ip']=='127.0.0.1' and props['online-mode']=='true' and Path('eula.txt').read_text()=='eula=true\n'
assert 'JAVA_TOOL_OPTIONS' not in os.environ

def log(s):print('[Server thread/INFO]: '+s,flush=True)
bootfile=Path('fake-boot.txt');boot=int(bootfile.read_text())+1 if bootfile.exists() else 1;bootfile.write_text(str(boot))
Path('fake-pid.txt').write_text(str(os.getpid()))
save=Path('fake-fall-save.json');state=json.loads(save.read_text()) if save.exists() else {'tick':0,'blocks':{}}
tick=state['tick'];blocks=state['blocks'];frozen=False;entity=None;removed=None;score=-1
FLOOR='8 200 8';LANDING='8 201 8';SUPPORT='8 204 8';START='8 205 8'
AIR='minecraft:air';STONE='minecraft:stone';SAND='minecraft:sand'

def advance(n):
    global tick,entity
    for _ in range(n):
        tick+=1
        if removed is not None:
            off=tick-removed
            if off==2:
                if MODE!='conservation':blocks.pop(START,None)
                entity=204.96
            elif 3<=off<=7:entity=entity-.75
            elif off==8:entity=None;blocks[LANDING]=SAND

def matches_block(cmd):
    words=cmd.split();i=1
    while words[i:i+2]==['if','block']:
        if blocks.get(' '.join(words[i+2:i+5]),AIR)!=words[i+5]:return False
        i+=6
    return words[i:i+2]==['run','say']

if boot>1 and MODE=='wrong_restart':blocks.pop(LANDING,None)
log('Starting minecraft server version 1.21.8');log('Done (0.001s)! For help, type "help"')
for line in sys.stdin:
    cmd=line.strip();w=cmd.split()
    with Path('fake-fall-commands.jsonl').open('a')as f:f.write(json.dumps({'boot':boot,'command':cmd})+'\n')
    if cmd.startswith('forceload add'):log('Marked 9 chunks in minecraft:overworld from [-1, -1] to [1, 1] to be force loaded')
    elif cmd.startswith('fill '):blocks.clear();log('No blocks were filled')
    elif cmd.startswith('setblock '):
        p=' '.join(w[1:4]);b=w[4]
        if b==AIR:
            blocks.pop(p,None)
            if p==SUPPORT:removed=tick
            if MODE=='support_clock_jump':tick+=1
        else:blocks[p]=b
        log('Changed the block at '+', '.join(w[1:4]))
    elif cmd=='scoreboard objectives add fallcount dummy':log('Created new objective [fallcount]')
    elif cmd.startswith('scoreboard players set #fall fallcount '):score=int(w[-1]);log('Score initialized')
    elif cmd.startswith('execute in minecraft:overworld store result score #fall fallcount if entity '):
        if MODE!='missing_store':score=(2 if MODE=='multiple_entities' else 1) if entity is not None else 0
        log('Score stored')
    elif cmd.startswith('execute if score #fall fallcount matches '):
        token=w[-1]
        if MODE=='dual_count' or score==int(w[6]):log('[Server] '+token)
        else:log('Test failed')
    elif cmd.startswith('execute if block '):
        if matches_block(cmd):log('[Server] '+w[-1])
        else:log('Test failed')
    elif cmd.startswith('execute in minecraft:overworld if entity '):
        if entity is not None and MODE!='wrong_nbt':log('[Server] '+w[-1])
        else:log('Test failed')
    elif cmd.startswith('execute in minecraft:overworld run data get entity '):
        if MODE=='bad_pos' and w[-1]=='Pos':log('Falling Block has the following entity data: [8.5d, NaNd, 8.5d]')
        elif w[-1]=='Pos':log(f'Falling Block has the following entity data: [8.5d, {entity}d, 8.5d]')
        elif w[-1]=='Motion':log('Falling Block has the following entity data: [0.0d, -0.75d, 0.0d]')
        else:log('Unexpected field')
    elif cmd.startswith('tick sprint '):advance(int(w[-1]));log('Sprint completed with 200 ticks per second, or 5.00 ms per tick')
    elif cmd=='tick freeze':frozen=True;log('The game is frozen')
    elif cmd=='tick unfreeze':frozen=False;log('The game is running normally')
    elif cmd=='tick step 1t':
        if not frozen:log('Wrong step state')
        else:log('Stepping 1 tick(s)');advance(2 if MODE=='step_jump' else 1)
    elif cmd=='time query gametime':
        if MODE=='clock_leak' and frozen:advance(1)
        log('The time is '+str(tick))
    elif cmd.startswith('say '):log('[Server] '+cmd[4:])
    elif cmd=='save-all flush':save.write_text(json.dumps({'tick':tick,'blocks':blocks}));log('Saved the game')
    elif cmd=='stop':log('Stopping server');raise SystemExit(0)
    else:log('Fake unsupported command')
raise SystemExit(18)
