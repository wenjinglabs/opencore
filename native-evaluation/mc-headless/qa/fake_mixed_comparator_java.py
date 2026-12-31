#!/usr/bin/env python3
"""Synthetic mixed comparator protocol with deliberately non-vanilla outputs."""
import json,os,sys
from pathlib import Path
MODE='ok'
if sys.argv[1:]==['-version']:
    print('openjdk version "21.0.1"',file=sys.stderr);raise SystemExit(0)
a=sys.argv[1:];jar=Path(a[a.index('-jar')+1]);assert jar.is_absolute()and jar.parent==Path.cwd()and jar.read_bytes()==b'FAKE MIXED COMPARATOR QA JAR';assert a[-1]=='nogui'and '-Djava.awt.headless=true'in a
p=dict(x.split('=',1)for x in Path('server.properties').read_text().splitlines()if '='in x);assert p['server-ip']=='127.0.0.1'and p['online-mode']=='true'and Path('eula.txt').read_text()=='eula=true\n';assert 'JAVA_TOOL_OPTIONS'not in os.environ

def log(s):print('[Server thread/INFO]: '+s,flush=True)
bootfile=Path('fake-boot.txt');boot=int(bootfile.read_text())+1 if bootfile.exists()else 1;bootfile.write_text(str(boot));Path('fake-pid.txt').write_text(str(os.getpid()))
save=Path('fake-mixed-save.json');state=json.loads(save.read_text())if save.exists()else {'tick':0,'blocks':{},'slots':{},'signal':0,'full_seen':False};tick=state['tick'];blocks=state['blocks'];slots={int(k):tuple(v)for k,v in state['slots'].items()};sig=state['signal'];full_seen=state['full_seen'];frozen=False;edited=False
CHEST='8 201 8';COMP='9 201 8';DUST='10 201 8';LAMP='11 201 8';AIR='minecraft:air';STONE='minecraft:stone';EGG='minecraft:egg';SHOVEL='minecraft:wooden_shovel'
if MODE=='wrong_restart'and boot>1:slots[2]=(EGG,1)

def update():
    global sig,full_seen
    x=tuple(slots[i]for i in sorted(slots));short={():0,((STONE,2),):1,((EGG,2),):2,((SHOVEL,1),(SHOVEL,1)):3,((STONE,64),(EGG,14)):4,((STONE,64),(EGG,15)):5,((STONE,64),(EGG,16),(SHOVEL,1)):6}
    if len(x)==27:sig=13 if x[1][1]==15 else 14;full_seen=True
    else:sig=short.get(x,1)
    if MODE=='inert':sig=0
    if MODE=='wrong_repeat'and full_seen and len(x)==3:sig=7
    if COMP in blocks:
        blocks[COMP]='minecraft:comparator[facing=west,mode=compare,powered='+str(sig>0).lower()+']';n=sig if MODE!='disagree_signal'else max(0,sig-1);blocks[DUST]='minecraft:redstone_wire[east=side,north=none,power='+str(n)+',south=none,west=side]';blocks[LAMP]='minecraft:redstone_lamp[lit='+str(sig>0).lower()+']'
def snbt():return '['+', '.join('{Slot: '+str(i)+'b, count: '+str(n)+', id: "'+k+'"}'for i,(k,n)in sorted(slots.items()))+']'
def matches(cmd):
    w=cmd.split();i=1
    while w[i:i+2]==['if','block']:
        if blocks.get(' '.join(w[i+2:i+5]),AIR)!=w[i+5]:return False
        i+=6
    return w[i:i+2]==['run','say']
log('Starting minecraft server version 1.21.8');log('Done (0.001s)! For help, type "help"')
for line in sys.stdin:
    cmd=line.strip();w=cmd.split()
    with Path('fake-mixed-commands.jsonl').open('a')as f:f.write(json.dumps({'boot':boot,'command':cmd})+'\n')
    if cmd.startswith('forceload add'):log('Marked 9 chunks in minecraft:overworld from [-1, -1] to [1, 1] to be force loaded')
    elif cmd.startswith('fill '):blocks.clear();log('No blocks were filled')
    elif cmd.startswith('setblock '):blocks[' '.join(w[1:4])]=w[4];log('Changed the block at '+', '.join(w[1:4]))
    elif cmd.startswith('item replace block '):
        idx=int(w[6].split('.')[1]);edited=True
        if MODE!='no_edit':
            if w[8]==AIR:slots.pop(idx,None)
            else:slots[idx]=(w[8],int(w[9]))
        if MODE=='edit_clock_jump':tick+=1
        log('Item replaced')
    elif cmd.startswith('data get block '):
        p=' '.join(w[3:6]);field=w[-1]
        if field=='Items':
            v=snbt()
            if MODE=='bad_identity'and edited:v=v.replace('minecraft:egg','minecraft:stone')
            if MODE=='bad_count'and edited:v=v.replace('minecraft:egg','minecraft:wooden_shovel')
            if MODE=='bad_type'and edited:v=v.replace('Slot: 0b','Slot: 0')
        elif field=='OutputSignal':
            v=str(sig)
            if MODE=='signal_tag_change'and edited:v+='b'
        elif p==COMP and field=='8':v='{components: {}, x: 9, y: 201, z: 8, id: "minecraft:comparator", OutputSignal: '+str(sig)+'}'
        else:v='unsupported'
        log(', '.join(w[3:6])+' has the following block data: '+v)
    elif cmd.startswith('execute if block '):
        if MODE=='dual_predicate'and w[-1].startswith('MCHEADLESS_MIXED_COMPARATOR_STAGE_0_COMP_'):log('[Server] '+w[-1])
        elif matches(cmd):log('[Server] '+w[-1])
        else:log('Test failed')
    elif cmd.startswith('tick sprint '):tick+=int(w[-1]);update();log('Sprint completed with 200 ticks per second, or 5.00 ms per tick')
    elif cmd=='tick freeze':frozen=True;log('The game is frozen')
    elif cmd=='tick unfreeze':frozen=False;log('The game is running normally')
    elif cmd=='time query gametime':
        if MODE=='clock_leak'and frozen:tick+=1
        log('The time is '+str(tick))
    elif cmd.startswith('say '):log('[Server] '+cmd[4:])
    elif cmd=='save-all flush':save.write_text(json.dumps({'tick':tick,'blocks':blocks,'slots':slots,'signal':sig,'full_seen':full_seen}));log('Saved the game')
    elif cmd=='stop':log('Stopping server');raise SystemExit(0)
    else:log('Fake unsupported command')
raise SystemExit(18)
