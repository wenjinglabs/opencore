#!/usr/bin/env python3
"""Synthetic piston protocol with authored moving state timeline (not vanilla)."""
import json,os,sys
from pathlib import Path
MODE='ok'
if sys.argv[1:]==['-version']:
    print('openjdk version "21.0.1"',file=sys.stderr);raise SystemExit(0)
a=sys.argv[1:];jar=Path(a[a.index('-jar')+1]);assert jar.is_absolute()and jar.parent==Path.cwd()and jar.read_bytes()==b'FAKE PISTON QA JAR';assert a[-1]=='nogui'and '-Djava.awt.headless=true'in a
p=dict(x.split('=',1)for x in Path('server.properties').read_text().splitlines()if '='in x);assert p['server-ip']=='127.0.0.1'and p['online-mode']=='true'and Path('eula.txt').read_text()=='eula=true\n';assert 'JAVA_TOOL_OPTIONS'not in os.environ

def log(s):print('[Server thread/INFO]: '+s,flush=True)
bootfile=Path('fake-boot.txt');boot=int(bootfile.read_text())+1 if bootfile.exists()else 1;bootfile.write_text(str(boot));Path('fake-pid.txt').write_text(str(os.getpid()))
save=Path('fake-piston-save.json');s=json.loads(save.read_text())if save.exists()else {'tick':0,'blocks':{}};tick=s['tick'];blocks=s['blocks'];frozen=False;start=None;on=False;bes={};reads=0
BASE='8 201 8';FRONT='9 201 8';TARGET='10 201 8';SOURCE='7 201 8';AIR='minecraft:air';STONE='minecraft:stone';P0='minecraft:piston[extended=false,facing=east]';P1='minecraft:piston[extended=true,facing=east]';MOV='minecraft:moving_piston[facing=east,type=normal]';HEAD='minecraft:piston_head[facing=east,short=false,type=normal]'
if MODE=='wrong_restart'and boot>1:blocks[TARGET]=AIR

def motion(p,moved,source,progress):
    if moved==STONE:b='{Name: "minecraft:stone"}'
    elif moved==HEAD:b='{Name: "minecraft:piston_head", Properties: {type: "normal", short: "false", facing: "east"}}'
    else:b='{Name: "minecraft:piston", Properties: {facing: "east", extended: "false"}}'
    return '{id: "minecraft:piston", components: {}, '+', '.join(k+': '+v for k,v in zip('xyz',p.split()))+', extending: '+('1b'if on else '0b')+', source: '+('1b'if source else '0b')+', facing: 5b, progress: '+str(progress)+'f, blockState: '+b+'}'

def advance(n):
    global tick,start,bes
    for _ in range(n):
        tick+=1
        if start is None:continue
        off=tick-start
        if off<=2:
            if MODE=='no_moving':continue
            if on:
                blocks[BASE]=P1;blocks[FRONT]=MOV;blocks[TARGET]=MOV;bes={FRONT:motion(FRONT,HEAD,True,(off-1)*.5),TARGET:motion(TARGET,STONE,False,(off-1)*.5)}
            else:
                blocks[BASE]=MOV;blocks[FRONT]=AIR;blocks[TARGET]=STONE;bes={BASE:motion(BASE,P0,True,(off-1)*.5)}
        else:
            if on:blocks[BASE]=P1;blocks[FRONT]=HEAD;blocks[TARGET]=STONE
            else:blocks[BASE]=P0;blocks[FRONT]=STONE if MODE=='wrong_retract'else AIR;blocks[TARGET]=AIR if MODE=='wrong_retract'else STONE
            bes={};start=None

def matches(cmd):
    w=cmd.split();i=1
    while w[i:i+2]==['if','block']:
        if blocks.get(' '.join(w[i+2:i+5]),AIR)!=w[i+5]:return False
        i+=6
    return w[i:i+2]==['run','say']
log('Starting minecraft server version 1.21.8');log('Done (0.001s)! For help, type "help"')
for line in sys.stdin:
    cmd=line.strip();w=cmd.split()
    with Path('fake-piston-commands.jsonl').open('a')as f:f.write(json.dumps({'boot':boot,'command':cmd})+'\n')
    if cmd.startswith('forceload add'):log('Marked 9 chunks in minecraft:overworld from [-1, -1] to [1, 1] to be force loaded')
    elif cmd.startswith('fill '):blocks.clear();log('No blocks were filled')
    elif cmd.startswith('setblock '):
        p=' '.join(w[1:4]);blocks[p]=w[4]
        if p==SOURCE:
            on=w[4]!='minecraft:air';start=tick
            if MODE=='source_clock_jump':tick+=1
        log('Changed the block at '+', '.join(w[1:4]))
    elif cmd.startswith('execute if block '):
        token=w[-1]
        if MODE=='dual_state'and token.startswith('MCHEADLESS_PISTON_EXTEND_0_base_'):log('[Server] '+token)
        elif MODE=='missing_state'and token.startswith('MCHEADLESS_PISTON_EXTEND_0_base_'):log('Test failed')
        elif matches(cmd):log('[Server] '+token)
        else:log('Test failed')
    elif cmd.startswith('data get block '):
        p=' '.join(w[3:6]);v=bes[p]
        if MODE=='bad_be_tag':v=v.replace('facing: 5b','facing: 5')
        if MODE=='be_recheck':reads+=1;v=v.replace('progress: 0.0f','progress: 0.25f')if reads%2 else v
        log(', '.join(w[3:6])+' has the following block data: '+v)
    elif cmd.startswith('tick sprint '):advance(int(w[-1]));log('Sprint completed with 200 ticks per second, or 5.00 ms per tick')
    elif cmd=='tick freeze':frozen=True;log('The game is frozen')
    elif cmd=='tick unfreeze':frozen=False;log('The game is running normally')
    elif cmd=='tick step 1t':log('Stepping 1 tick(s)');advance(2 if MODE=='step_jump'else 1)
    elif cmd=='time query gametime':
        if MODE=='clock_leak'and frozen:advance(1)
        log('The time is '+str(tick))
    elif cmd.startswith('say '):log('[Server] '+cmd[4:])
    elif cmd=='save-all flush':save.write_text(json.dumps({'tick':tick,'blocks':blocks}));log('Saved the game')
    elif cmd=='stop':log('Stopping server');raise SystemExit(0)
    else:log('Fake unsupported command')
raise SystemExit(18)
