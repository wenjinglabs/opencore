#!/usr/bin/env python3
"""Pinned 1.21.8 finite water branching around a removable stone obstacle.
Actual per-cell complementary predicates and closed Anvil state; no assumed
shortest path, no fluid level synthesis, no falling or source regeneration.
"""
import argparse,hashlib,json,os,re,resource,subprocess,sys,time
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from anvil_probe import ProbeError,read_region,parse_chunk,export_section
from water_channel_fixture import prepare,sprint,canonical_entry,observed_level
from hopper_timing_fixture import FILL_ACK
from lamp_timing_fixture import need

ORIGIN=(0,192,0);MIN=(-16,176,-16);MAX=(31,223,31);AIR='minecraft:air';STONE='minecraft:stone';WATER='minecraft:water'
FLOOR=tuple((x,200,z)for z in range(6,11)for x in range(1,12));TOP=tuple((x,201,z)for z in range(6,11)for x in range(1,12));CHANNEL=tuple((x,201,8)for x in range(2,11))+tuple((x,201,z)for z in(7,9)for x in range(4,7));SOURCE=(2,201,8);BLOCKER=(5,201,8);WALLS=tuple(p for p in TOP if p not in set(CHANNEL));PERMANENT=set(FLOOR)|set(WALLS);PHASES=('blocked','open','removed','restart_removed');SETTLE=240


def setblock(console,p,b,timeout):
    console.send('setblock '+' '.join(map(str,p))+' '+b);console.wait(INFO+r'Changed the block at '+', '.join(map(str,p))+r'\.?\s*$',timeout,'water_obstacle_setblock_ack')

def fill(console,a,b,material,limit,timeout):
    console.send('fill '+' '.join(map(str,a+b))+' '+material);m=console.wait(FILL_ACK,timeout,'water_obstacle_fill_ack');n=0 if m[1]is None else int(m[1]);need(0<=n<=limit,'water obstacle fill count out of bound');return n

def choose(console,p,token,timeout):
    choices={'air':None,'stone':'stone',**{'level'+str(n):n for n in range(16)}}
    for k,v in choices.items():
        b=AIR if v is None else STONE if v=='stone'else WATER+'[level='+str(v)+']';console.send(state_predicate([(p,b)],token+'_'+k))
    console.send('say '+token+'_END');pat=re.compile(INFO+r'(?:\[Not Secure\]\s+)?\[Server\]\s+'+re.escape(token)+r'_('+'|'.join(choices)+r'|END)\s*$');seen=[];deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        x=console.wait(pat,max(.05,deadline-time.monotonic()),'water_obstacle_cell_choice')[1]
        if x=='END':break
        seen.append(x);need(len(seen)<=1,'ambiguous water obstacle state predicate')
    else:raise Failure('water obstacle cell barrier missing')
    need(len(seen)==1,'unknown or absent water obstacle cell state');return choices[seen[0]]

def live_levels(console,token,timeout):return [choose(console,p,token+'_'+str(i),timeout)for i,p in enumerate(CHANNEL)]

def validate_phase(levels,phase):
    need(phase in PHASES and type(levels)is list and len(levels)==len(CHANNEL),'bad water obstacle phase/length');active=phase in('blocked','open')
    for p,v in zip(CHANNEL,levels):
        need(v is None or v=='stone'or(type(v)is int and 0<=v<=15),'bad observed level type')
        if p==BLOCKER and phase=='blocked':need(v=='stone','initial water obstacle missing')
        else:need(v!='stone','unexpected channel stone')
        if type(v)is int:need(v<=7,'falling water observed in enclosed level channel')
        if active and p==SOURCE:need(type(v)is int and v==0,'source level not confirmed')
        elif active:need(type(v)is not int or v!=0,'unexpected regenerated source')
        else:need(v is None,'water remain/regen after drain')

def setup(console,timeout):
    need(len(FLOOR)==55 and len(WALLS)==40 and len(CHANNEL)==15 and len(PERMANENT)==95 and BLOCKER in CHANNEL and SOURCE in CHANNEL and BLOCKER!=SOURCE,'invalid fixed water obstacle geometry');clears=[]
    for y in range(176,224,8):clears.append(fill(console,(-16,y,-16),(31,y+7,31),AIR,18432,timeout))
    f=fill(console,(1,200,6),(11,200,10),STONE,55,timeout);w=fill(console,(1,201,6),(11,201,10),STONE,55,timeout);need(f==55 and w==55,'fixed cleared floors/walls not exactly created')
    for p in CHANNEL:
        if p!=BLOCKER:setblock(console,p,AIR,timeout)
    setblock(console,SOURCE,WATER+'[level=0]',timeout)
    return {'clear_changed_blocks_per_slab':clears,'floor_blocks_placed':f,'top_blocks_placed':w,'channel_open_cells':14}

def decode(entry):
    ident,props=canonical_entry(entry)
    if ident==STONE:need(props=={},'unexpected stone properties');return 'stone'
    return observed_level(entry)

def want_block(p,phase,levels):
    if p in PERMANENT:return STONE,{}
    if p in CHANNEL:
        v=levels[CHANNEL.index(p)]
        return (AIR,{})if v is None else(STONE,{})if v=='stone'else(WATER,{'level':str(v)})
    return AIR,{}

def audit_saved(work,phase,live):
    region=Path(work)/'smoke-world'/'region';observed={};cells=stone=0;channel_set=set(CHANNEL)
    for cz in range(-1,2):
        for cx in range(-1,2):
            parts=parse_chunk(read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz),cx,cz)
            for sy in range(11,14):
                b=parts.get(sy);need(b is not None,'missing saved water obstacle margin section')
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16);v=b.entries[b.index_at(i)]
                    if p in channel_set:observed[p]=decode(v)
                    else:need(canonical_entry(v)==((STONE,{})if p in PERMANENT else(AIR,{})),'unexpected water obstacle margin block '+str(p))
                    stone+=v['id']==STONE;cells+=1
    need(cells==110592 and len(observed)==15,'incomplete water obstacle margin');levels=[observed[p]for p in CHANNEL];validate_phase(levels,phase);need(levels==live,'closed block levels differ from live exact predicates');need(stone==95+int(phase=='blocked'),'unexpected saved stone count')
    sec=export_section(region,ORIGIN)
    for i,j in enumerate(sec['states']):
        p=(i%16,192+i//256,(i//16)%16);need(canonical_entry(sec['palette'][j])==want_block(p,phase,levels),'closed water obstacle target mismatch')
    path=Path(work)/f'water-obstacle-private-{phase}-x0-y192-z0.json';raw=json.dumps(sec,ensure_ascii=True,separators=(',',':')).encode();need(len(raw)<=512*1024,'water obstacle snapshot exceeds cap');fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,'wb')as f:f.write(raw)
    return {'phase':phase,'observed_levels':levels,'margin_block_cells_verified':cells,'target_cells_verified':4096,'stone_count':stone,'source_cells':sum(type(v)is int and v==0 for v in levels),'flowing_cells':sum(type(v)is int and v>0 for v in levels),'falling_levels':sum(type(v)is int and v>=8 for v in levels),'live_saved_exact':True,'snapshot_file':path.name,'sha256':hashlib.sha256(raw).hexdigest()}

def run(args,result,*,test_pin=None):
    work,argv=prepare(args,result,test_pin);result.update(fixture='water-obstacle-branch',result_scope='observed_water_levels_only_no_shortest_path_assumption',geometry={'origin':list(ORIGIN),'margin_origin':list(MIN),'margin_dimensions':[48]*3,'floor_rectangle':[1,200,6,11,200,10],'top_rectangle':[1,201,6,11,201,10],'channel_positions':[list(p)for p in CHANNEL],'source':list(SOURCE),'blocker':list(BLOCKER),'permanent_stone_count':95,'settle_ticks':SETTLE},runs=[]);previous=None
    for phase in PHASES:
        r={'phase':phase};result['runs'].append(r);console=Console(argv,work,phase)
        try:
            r.update(console.ready(args.ready_timeout));r['ready']=True;console.send('forceload add -16 -16 31 31');r['preload_settle']=sprint(console,40,args.command_timeout)
            if phase=='blocked':r['setup']=setup(console,args.command_timeout)
            else:
                prior=live_levels(console,'MCHEADLESS_WATER_OBSTACLE_PRE_'+phase.upper(),args.command_timeout);r['preceding_live_levels']=prior;need(prior==previous,'preceding saved water obstacle state not preserved');r['preceding_state_verified']=True
                if phase=='open':setblock(console,BLOCKER,AIR,args.command_timeout)
                elif phase=='removed':setblock(console,SOURCE,AIR,args.command_timeout)
            r['settle']=sprint(console,SETTLE,args.command_timeout);live=live_levels(console,'MCHEADLESS_WATER_OBSTACLE_'+phase.upper(),args.command_timeout);r['live_levels']=live;validate_phase(live,phase)
            console.send('save-all flush');console.wait(INFO+r'Saved the game\s*$',args.command_timeout,'water_obstacle_save');r['save_flush']=True;r['exit_code']=console.stop(args.command_timeout)
        finally:console.cleanup()
        if test_pin is None:r['saved_state']=audit_saved(work,phase,live);previous=r['saved_state']['observed_levels']
        else:r['saved_state_skipped']='synthetic protocol fixture has no Anvil data';previous=live
    if sys.platform=='linux':result['peak_child_rss_kib']=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    result['status']='pass'

def main(argv=None,*,test_pin=None):
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--jar',type=Path,required=True);p.add_argument('--work-dir',type=Path,required=True);p.add_argument('--expected-sha1',default=OFFICIAL_SHA1);p.add_argument('--java',default='java');p.add_argument('--accept-eula',action='store_true');p.add_argument('--ready-timeout',type=bounded_int(1,600),default=180);p.add_argument('--command-timeout',type=bounded_int(1,180),default=60);p.add_argument('--heap-mib',type=bounded_int(512,4096),default=1024);a=p.parse_args(argv);r={'schema_version':1,'status':'failed','scope':'dedicated_server_no_players_no_rendering'}
    try:run(a,r,test_pin=test_pin)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError)as e:r['error']=str(e)[:1000]
    except KeyboardInterrupt:r['error']='interrupted'
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r['status']=='pass'else 1
if __name__=='__main__':raise SystemExit(main())
