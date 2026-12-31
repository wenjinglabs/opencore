#!/usr/bin/env python3
"""Synthetic bounded furnace protocol; not vanilla source or physics."""
import json,os,sys
from pathlib import Path
MODE='ok'
if sys.argv[1:]==['-version']:
    print('openjdk version "21.0.1"',file=sys.stderr);raise SystemExit(0)
argv=sys.argv[1:];jar=Path(argv[argv.index('-jar')+1]);assert jar.is_absolute()and jar.parent==Path.cwd()and jar.read_bytes()==b'FAKE FURNACE QA JAR';assert argv[-1]=='nogui'and '-Djava.awt.headless=true'in argv
p=dict(x.split('=',1)for x in Path('server.properties').read_text().splitlines()if '='in x);assert p['server-ip']=='127.0.0.1'and p['online-mode']=='true'and Path('eula.txt').read_text()=='eula=true\n';assert 'JAVA_TOOL_OPTIONS'not in os.environ

def log(s):print('[Server thread/INFO]: '+s,flush=True)
bootfile=Path('fake-boot.txt');boot=int(bootfile.read_text())+1 if bootfile.exists()else 1;bootfile.write_text(str(boot));Path('fake-pid.txt').write_text(str(os.getpid()))
save=Path('fake-furnace-save.json');s=json.loads(save.read_text())if save.exists()else {'tick':0,'blocks':{},'input':0,'fuel':0,'output':0,'spent':0,'total':10,'remain':0,'fuel_total':0}
tick=s['tick'];blocks=s['blocks'];inp=s['input'];fuel=s['fuel'];out=s['output'];spent=s['spent'];total=s['total'];remain=s['remain'];fuel_total=s['fuel_total'];frozen=False;inserted=False;queries=0
FURNACE='8 201 8';AIR='minecraft:air'
if MODE=='wrong_restart'and boot>1:out=0

def lit():return remain>0

def update_block():
    if FURNACE in blocks:blocks[FURNACE]='minecraft:furnace[facing=north,lit='+str(lit()).lower()+']'

def advance(n):
    global tick,inp,fuel,out,spent,remain,fuel_total
    for _ in range(n):
        tick+=1
        if remain:remain-=1
        if not remain and inp and fuel:
            fuel=0;remain=fuel_total=40
        if remain and inp:
            spent+=1
            if spent>=total:
                inp=0;out=1 if MODE!='bad_output'else 2;spent=0
        update_block()

def items():
    return '['+', '.join('{count: '+str(n)+', Slot: '+str(i)+'b, id: "'+name+'"}'for i,n,name in ((0,inp,'minecraft:cobblestone'),(1,fuel,'minecraft:coal'),(2,out,'minecraft:stone'))if n)+']'
def counters():
    return {'cooking_time_spent':str(spent),'cooking_total_time':str(total),'lit_time_remaining':str(remain),'lit_total_time':str(fuel_total)}
def matches(cmd):
    w=cmd.split();i=1
    while w[i:i+2]==['if','block']:
        if blocks.get(' '.join(w[i+2:i+5]),AIR)!=w[i+5]:return False
        i+=6
    return w[i:i+2]==['run','say']
log('Starting minecraft server version 1.21.8');log('Done (0.001s)! For help, type "help"')
for line in sys.stdin:
    cmd=line.strip();w=cmd.split()
    with Path('fake-furnace-commands.jsonl').open('a')as f:f.write(json.dumps({'boot':boot,'command':cmd})+'\n')
    if cmd.startswith('forceload add'):log('Marked 9 chunks in minecraft:overworld from [-1, -1] to [1, 1] to be force loaded')
    elif cmd.startswith('fill '):blocks.clear();log('No blocks were filled')
    elif cmd.startswith('setblock '):blocks[' '.join(w[1:4])]=w[4];log('Changed the block at '+', '.join(w[1:4]))
    elif cmd.startswith('item replace block '):
        if MODE!='no_insert':
            if 'container.0'in w:inp=1
            elif 'container.1'in w:fuel=1
        inserted=True
        if MODE=='insert_clock_jump':tick+=1
        log('Replaced item')
    elif cmd.startswith('data get block '):
        field=w[-1]
        if field=='8':
            c=counters()
            if MODE=='missing_counter':del c['lit_total_time']
            value='{id: "minecraft:furnace", Items: [], '+', '.join(k+': '+v for k,v in c.items())+', RecipesUsed: {}, x: 8, y: 201, z: 8}'
        elif field=='Items':
            value=items()
            if MODE=='bad_items'and inserted:value='[{count: 1b, Slot: 0b, id: "minecraft:cobblestone"}]'
        elif field in counters():
            value=counters()[field]
            if MODE=='counter_tag_change'and inserted:value+='s'
            if MODE=='counter_recheck'and inserted and field=='cooking_time_spent':queries+=1;value=str(spent+queries%2)
        else:value='unsupported'
        log('8, 201, 8 has the following block data: '+value)
    elif cmd.startswith('execute if block '):
        if MODE=='dual_lit'and w[-1].endswith(('_LIT','_UNLIT'))or matches(cmd):log('[Server] '+w[-1])
        else:log('Test failed')
    elif cmd.startswith('tick sprint '):advance(int(w[-1]));log('Sprint completed with 200 ticks per second, or 5.00 ms per tick')
    elif cmd=='tick freeze':frozen=True;log('The game is frozen')
    elif cmd=='tick unfreeze':frozen=False;log('The game is running normally')
    elif cmd.startswith('tick step '):
        n=int(w[-1][:-1]);log(f'Stepping {n} tick(s)');advance(n+1 if MODE=='step_jump'else n)
    elif cmd=='time query gametime':
        if MODE=='clock_leak'and frozen:advance(1)
        log('The time is '+str(tick))
    elif cmd.startswith('say '):log('[Server] '+cmd[4:])
    elif cmd=='save-all flush':save.write_text(json.dumps({'tick':tick,'blocks':blocks,'input':inp,'fuel':fuel,'output':out,'spent':spent,'total':total,'remain':remain,'fuel_total':fuel_total}));log('Saved the game')
    elif cmd=='stop':log('Stopping server');raise SystemExit(0)
    else:log('Fake unsupported command')
raise SystemExit(18)
