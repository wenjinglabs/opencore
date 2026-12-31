#!/usr/bin/env python3
"""Controlled fake Java executable for tests. No Minecraft/JAR/network activity."""
from pathlib import Path
import json,os,sys,time
mode=os.environ.get('MC_HEADLESS_QA_MODE','ok')
def log(s):print('[Server thread/INFO]: '+s,flush=True)
if sys.argv[1:]==['-version']:
    print('openjdk version "17.0.1" 2024-01-01' if mode=='bad_version' else 'openjdk version "21.0.1" 2024-01-01',file=sys.stderr);raise SystemExit(0)
args=sys.argv[1:]
jar=Path(args[args.index('-jar')+1]) if '-jar' in args else None
if jar is None or not jar.is_absolute() or jar.read_bytes()!=b'FAKE QA JAR - NO MINECRAFT' or args[-1]!='nogui' or '-Djava.awt.headless=true' not in args:
    print('FAKE QA invalid command',flush=True);raise SystemExit(90)
cwd=Path.cwd();props={}
for line in Path('server.properties').read_text().splitlines():
    if '=' in line and not line.lstrip().startswith('#'):
        k,v=line.split('=',1);props[k]=v
assert props.get('server-ip')=='127.0.0.1',props
assert props.get('online-mode')=='true',props
assert props.get('server-port')=='0' and props.get('white-list')=='true' and props.get('enforce-whitelist')=='true',props
assert props.get('enable-status')=='false' and props.get('max-players')=='1',props
assert os.environ.get('HOME')==str(cwd) and os.environ.get('TMPDIR')==str(cwd)
assert 'MC_HEADLESS_QA_MODE' not in os.environ and 'JAVA_TOOL_OPTIONS' not in os.environ
for field in ('enable-query','enable-rcon'):
    assert props.get(field,'false')=='false',props
assert 'eula=true' in Path('eula.txt').read_text(), 'explicit fake-only EULA flag should create local test marker'
# Artifacts are synthetic, isolated, and used to check subprocess CWD/start count.
bootfile=Path('fake-boot.txt');boots=int(bootfile.read_text())+1 if bootfile.exists() else 1;bootfile.write_text(str(boots))
Path('fake-pid.txt').write_text(str(os.getpid()))
Path('fake-command-line.json').write_text(json.dumps(args))
if mode=='startup_timeout': time.sleep(15);raise SystemExit(79)
if mode=='startup_nonzero': print('[Server thread/ERROR]: FAKE intentional startup failure',flush=True);raise SystemExit(17)
log('Starting minecraft server version 1.21.7' if mode=='wrong_log_version' else 'Starting minecraft server version 1.21.8')
if mode=='false_ready':
    print('FAKE not actually Done (1.0s)! For help, type "help" in an echoed input',flush=True);time.sleep(15);raise SystemExit(78)
if mode=='echo_ready':
    print('[Server thread/ERROR]: echoed Done (0.001s)! For help, type "help"',flush=True)
else:log('Done (0.001s)! For help, type "help"')
edited=False
world=Path('world');world.mkdir(exist_ok=True)
saved=world/'fake-blocks.json'
# Deliberately tiny fixture-state map, not a Minecraft implementation. It
# checks that the runner issues explicit state predicates and that no second
# edit hides a missing/mutated first-boot value.
blocks=json.loads(saved.read_text()) if saved.exists() else {}
if mode=='typed_restart_corrupt' and boots>1:blocks['5 100 1']='minecraft:oak_log[axis=y]'
if mode=='light_restart_corrupt' and boots>=4:blocks['8 200 8']='minecraft:glowstone'
def simulate_synthetic_redstone():
    # Synthetic protocol fixture, never a substitute for the actual server.
    # Calculate only the fixed straight-line states the real test independently
    # asserts and exports. No general Minecraft/redstone simulation.
    for n,z in ((2,1),(5,4),(15,7),(16,10),(17,13)):
        on=blocks.get(f"1 101 {z}")=="minecraft:redstone_block"
        for x in range(2,n+2):
            p=f"{x} 101 {z}"
            if blocks.get(p,"").startswith("minecraft:redstone_wire["):
                power=max(0,17-x) if on else 0
                if mode=="redstone_restart_bad_power" and boots>=4 and n==5 and x==3:power=2
                blocks[p]=f"minecraft:redstone_wire[east=side,north=none,power={power},south=none,west=side]"
        p=f"{n+2} 101 {z}"
        if blocks.get(p,"").startswith("minecraft:redstone_lamp["):
            lit=on and n<=15
            if mode=="redstone_off_bad_lamp" and not on and n==5:lit=True
            blocks[p]="minecraft:redstone_lamp[lit="+str(lit).lower()+"]"

def predicate_matches(command):
    words=command.split()
    if not words or words[0]!='execute':return False
    i=1;checks=0
    while words[i:i+2]==['if','block']:
        pos=' '.join(words[i+2:i+5]);state=words[i+5]
        if blocks.get(pos,"minecraft:air")!=state:return False
        i+=6;checks+=1
    return checks>0 and words[i:i+2]==['run','say']
for line in sys.stdin:
    command=line.strip()
    with Path('fake-commands.jsonl').open('a') as f:f.write(json.dumps({'boot':boots,'command':command})+'\n')
    if command.startswith('forceload add'):
        log('Marked chunk [0, 0] in minecraft:overworld to be force loaded')
    elif command.startswith('fill '):
        t=command.split();a=list(map(int,t[1:4]));b=list(map(int,t[4:7]))
        if t[7]=="minecraft:air":
            # The synthetic map is sparse; don't allocate thousands of fake
            # empty blocks for the actual fixture's bounded clear slabs.
            for pos in list(blocks):
                p=list(map(int,pos.split()))
                if all(a[i]<=p[i]<=b[i] for i in range(3)):blocks.pop(pos)
        else:
            for x in range(a[0],b[0]+1):
                for y in range(a[1],b[1]+1):
                    for z in range(a[2],b[2]+1):blocks[f'{x} {y} {z}']=t[7]
        edited=True;log('Successfully filled 9 block(s)')
    elif command.startswith('setblock '):
        t=command.split();pos=' '.join(t[1:4]);state=t[4];edited=True
        if not (mode=='typed_missing_property' and state.startswith('minecraft:snow[')) and not (mode=='light_missing_source' and state=='minecraft:glowstone'):
            blocks[pos]=state
            if state=='minecraft:snow[layers=1]' and blocks.get('6 100 3')=='minecraft:grass_block[snowy=false]':
                blocks['6 100 3']='minecraft:grass_block[snowy=true]'
        log('Changed the block at '+', '.join(t[1:4]))
    elif 'MCHEADLESS_EDIT_OK' in command:
        if mode=='missing_edit':
            log('Test failed')
        elif mode=='echo_edit':
            print('[Server thread/ERROR]: Unknown command: '+command,flush=True)
        elif mode=='echo_say':print('[Server thread/ERROR]: echoed [Server] MCHEADLESS_EDIT_OK',flush=True)
        elif edited and predicate_matches(command):log('[Server] MCHEADLESS_EDIT_OK')
        else:log('Test failed')
    elif 'MCHEADLESS_REDSTONE_' in command or 'MCHEADLESS_LIGHT_' in command:
        if predicate_matches(command):log('[Server] '+command.split()[-1])
        else:log('Test failed')
    elif command.startswith('tick sprint'):
        simulate_synthetic_redstone()
        if mode=='bad_tick':log('Sprint completed with an average of NaN ticks per second, or NaN ms per tick')
        elif mode=='zero_tick':log('Sprint completed with an average of 0.00 ticks per second, or 0.00 ms per tick')
        elif mode=='missing_tick':log('Sprint still running')
        elif mode=='echo_tick':print('[Server thread/ERROR]: echoed Sprint completed with an average of 500.00 ticks per second, or 2.00 ms per tick',flush=True)
        elif mode=='bad_tick_negative':log('Sprint completed with an average of -500 ticks per second, or -2 ms per tick')
        else:log('Sprint completed with an average of 500.00 ticks per second, or 2.00 ms per tick')
    elif command=='save-all flush':
        if edited:
            saved.write_text(json.dumps(blocks))
            (world/'level.dat').write_bytes(b'FAKE WORLD DATA')
        if mode=='missing_saved':log('Saving intentionally incomplete')
        elif mode=='echo_saved':print('[Server thread/ERROR]: echoed Saved the game',flush=True)
        else:log('Saved the game')
    elif 'MCHEADLESS_RESTART_OK' in command:
        if mode=='persistence_fail' or not saved.exists() or boots<2 or not predicate_matches(command):log('Test failed')
        else:log('[Server] MCHEADLESS_RESTART_OK')
    elif command=='stop':
        if mode=='stop_timeout':time.sleep(15);raise SystemExit(77)
        if mode=='echo_stop':print('[Server thread/ERROR]: echoed Stopping server',flush=True)
        elif mode!='missing_stopping':log('Stopping server')
        if mode=='shutdown_nonzero':raise SystemExit(19)
        raise SystemExit(0)
    else:
        log('FAKE received unknown QA command')
raise SystemExit(18)
