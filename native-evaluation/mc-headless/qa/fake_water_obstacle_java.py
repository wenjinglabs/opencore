#!/usr/bin/env python3
"""Synthetic branch protocol; deliberately non-BFS level assignments."""
import json,os,sys
from pathlib import Path
MODE='ok'
if sys.argv[1:]==['-version']:
    print('openjdk version "21.0.1"',file=sys.stderr);raise SystemExit(0)
a=sys.argv[1:];jar=Path(a[a.index('-jar')+1]);assert jar.is_absolute()and jar.parent==Path.cwd()and jar.read_bytes()==b'FAKE WATER BRANCH QA JAR';assert a[-1]=='nogui'and '-Djava.awt.headless=true'in a
p=dict(x.split('=',1)for x in Path('server.properties').read_text().splitlines()if '='in x);assert p['server-ip']=='127.0.0.1'and p['online-mode']=='true'and Path('eula.txt').read_text()=='eula=true\n';assert 'JAVA_TOOL_OPTIONS'not in os.environ

def log(s):print('[Server thread/INFO]: '+s,flush=True)
bootfile=Path('fake-boot.txt');boot=int(bootfile.read_text())+1 if bootfile.exists()else 1;bootfile.write_text(str(boot));Path('fake-pid.txt').write_text(str(os.getpid()))
save=Path('fake-water-obstacle-save.json');s=json.loads(save.read_text())if save.exists()else {'blocks':{},'source':False,'blocked':True};blocks=s['blocks'];source=s['source'];blocked=s['blocked'];edited=False
AIR='minecraft:air';STONE='minecraft:stone';WATER='minecraft:water';SRC='2 201 8';BLOCKER='5 201 8';CHANNEL=[f'{x} 201 8'for x in range(2,11)]+[f'{x} 201 {z}'for z in(7,9)for x in range(4,7)]
BLOCKED=[0,1,2,'stone',5,6,7,None,None,3,4,5,3,6,7];OPEN=[0,1,2,3,4,5,6,7,None,2,4,5,3,4,6]

def solve():
    v=list(BLOCKED if blocked else OPEN)if source else [None]*15
    if source and MODE=='regenerated':v[1]=0
    if source and MODE=='falling':v[2]=8
    if source and MODE=='missing_source':v[0]=1
    if source and blocked and MODE=='blocker_missing':v[3]=None
    if not source and boot>=3 and MODE=='drain_stale':v[1]=7
    if boot==2 and not edited and MODE=='preceding_changed':v[1]=2
    if boot==4 and MODE=='wrong_restart':v[1]=7
    for p,x in zip(CHANNEL,v):blocks[p]=AIR if x is None else STONE if x=='stone'else WATER+'[level='+str(x)+']'

def matches(cmd):
    w=cmd.split();i=1
    while w[i:i+2]==['if','block']:
        if blocks.get(' '.join(w[i+2:i+5]),AIR)!=w[i+5]:return False
        i+=6
    return w[i:i+2]==['run','say']
log('Starting minecraft server version 1.21.8');log('Done (0.001s)! For help, type "help"')
for line in sys.stdin:
    cmd=line.strip();w=cmd.split()
    with Path('fake-water-obstacle-commands.jsonl').open('a')as f:f.write(json.dumps({'boot':boot,'command':cmd})+'\n')
    if cmd.startswith('forceload add'):log('Marked 9 chunks to be force loaded')
    elif cmd.startswith('fill '):
        if w[-1]==AIR:blocks.clear();log('No blocks were filled')
        else:
            if w[2]=='201':
                for p in CHANNEL:blocks[p]=STONE
            log('Successfully filled '+('54'if MODE=='bad_floor_count'else '55')+' blocks')
    elif cmd.startswith('setblock '):
        p=' '.join(w[1:4]);b=w[4];blocks[p]=b;edited=True
        if p==SRC:source=b==WATER+'[level=0]'
        if p==BLOCKER:blocked=b==STONE
        log('Changed the block at '+', '.join(w[1:4]))
    elif cmd.startswith('tick sprint '):
        if source or boot>=3:solve()
        log('Sprint completed with 200 ticks per second, or 5.00 ms per tick')
    elif cmd.startswith('execute if block '):
        token=w[-1]
        if MODE=='dual_marker'and token.startswith('MCHEADLESS_WATER_OBSTACLE_BLOCKED_0_'):log('[Server] '+token)
        elif MODE=='missing_marker'and token.startswith('MCHEADLESS_WATER_OBSTACLE_BLOCKED_0_'):log('Test failed')
        elif matches(cmd):log('[Server] '+token)
        else:log('Test failed')
    elif cmd.startswith('say '):log('[Server] '+cmd[4:])
    elif cmd=='save-all flush':save.write_text(json.dumps({'blocks':blocks,'source':source,'blocked':blocked}));log('Saved the game')
    elif cmd=='stop':log('Stopping server');raise SystemExit(0)
    else:log('Fake unsupported command')
raise SystemExit(18)
