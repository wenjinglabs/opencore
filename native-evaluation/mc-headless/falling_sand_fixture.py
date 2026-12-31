#!/usr/bin/env python3
"""Pinned vanilla 1.21.8 single falling sand on a stone floor, frozen ticks.

Entity observations are scoped to the controlled 48^3 box, not inferred from
block disappearance. Exact count is stored in a scratch scoreboard, queried
by complementary predicates, and reverified around bounded Pos/Motion data.
No player/client, entity UUID, raw logs or world uploads. Closed Anvil proof.
"""
import argparse,hashlib,json,math,os,re,resource,subprocess,sys,time
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from anvil_probe import ProbeError,read_region,parse_chunk,export_section
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import need,freeze,stable_time,one_tick,query_time,UNFREEZE,DOC_URL

ORIGIN=(0,192,0)
CLEAR_MIN=(-16,176,-16)
CLEAR_MAX=(31,223,31)
FLOOR=(8,200,8)
LANDING=(8,201,8)
SUPPORT=(8,204,8)
START=(8,205,8)
AIR='minecraft:air';STONE='minecraft:stone';SAND='minecraft:sand'
SEL_BODY='type=minecraft:falling_block,x=-16,y=176,z=-16,dx=47,dy=47,dz=47'
SEL='@e['+SEL_BODY+']'
UNIQUE='@e['+SEL_BODY+',limit=1]'
SAND_SEL='@e['+SEL_BODY+',nbt={BlockState:{Name:"minecraft:sand"}}]'
OBJECTIVE='fallcount'
MAX_STEPS=64
FILL_ACK=re.compile(INFO+r'(?:No blocks were filled|Successfully filled ([0-9]+) block(?:s|\(s\))?)\.?\s*$')
# Entity display name is checked, not interpreted as an ID: exact sand NBT
# is separately asserted before data get. Each double must be finite SNBT.
NUM=r'([+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)d'
VEC_LINE=re.compile(INFO+r'(?:Falling Block|Sand|Falling Sand|Block of Sand) has the following entity data: \['+NUM+r',\s*'+NUM+r',\s*'+NUM+r'\]\s*$')

def choose(console,token,candidates,timeout,stage):
    """One actual positive marker and an ordered barrier; never infer false."""
    need(token.startswith('MCHEADLESS_FALL_') and len(candidates)<=8,'invalid local predicate token')
    names={name:value for name,_,value in candidates}
    need(len(names)==len(candidates),'duplicate choice names')
    for name,cmd,_ in candidates:console.send(cmd+' run say '+token+'_'+name)
    console.send('say '+token+'_END')
    pat=re.compile(INFO+r'(?:\[Not Secure\]\s+)?\[Server\]\s+'+re.escape(token)+r'_('+'|'.join(map(re.escape,names))+r'|END)\s*$')
    seen=[];deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        item=console.wait(pat,max(.05,deadline-time.monotonic()),stage)[1]
        if item=='END':break
        seen.append(item)
        need(len(seen)<=1,stage+': ambiguous predicate outputs')
    else:raise Failure(stage+': no ordered barrier')
    need(len(seen)==1,stage+': no unique predicate confirmation')
    return names[seen[0]]

def block_choice(console,p,token,timeout):
    xyz=' '.join(map(str,p))
    return choose(console,token,[('AIR','execute if block '+xyz+' '+AIR,False),('SAND','execute if block '+xyz+' '+SAND,True)],timeout,'block_air_or_sand')

def count_entity(console,token,timeout):
    # Sentinel ensures an unsuccessful/missing store is never accepted as zero.
    console.send('scoreboard players set #fall '+OBJECTIVE+' -1')
    console.send('execute in minecraft:overworld store result score #fall '+OBJECTIVE+' if entity '+SEL)
    return choose(console,token,[('ZERO','execute if score #fall '+OBJECTIVE+' matches 0',0),
                                 ('ONE','execute if score #fall '+OBJECTIVE+' matches 1',1)],timeout,'falling_entity_count')

def query_vec(console,name,timeout):
    need(name in ('Pos','Motion'),'invalid entity data field')
    console.send('execute in minecraft:overworld run data get entity '+UNIQUE+' '+name)
    m=console.wait(VEC_LINE,timeout,'falling_entity_'+name)
    strings=list(m.groups())
    need(all(len(s)<=64 for s in strings),'entity decimal exceeds bound')
    values=[float(s) for s in strings]
    need(all(math.isfinite(v) and abs(v)<=1024 for v in values),'invalid bound/finite entity decimal')
    return strings,values

def initialize_count(console,timeout,restart=False):
    # Objective persists across restart; never re-add on restart.
    if not restart:
        console.send('scoreboard objectives add '+OBJECTIVE+' dummy')
        console.wait(INFO+r'Created new objective \[fallcount\]\s*$',timeout,'create_count_objective')

def exact_controls(console,token,timeout,*,initial=False):
    controls=[(FLOOR,STONE),((8,202,8),AIR),((8,203,8),AIR),(SUPPORT,STONE if initial else AIR)]
    console.send(state_predicate(controls,token+'_CONTROLS'))
    console.wait(marker(token+'_CONTROLS'),timeout,'sand_controls')

def observe(console,token,tick,timeout,*,initial=False):
    before=query_time(console,timeout);need(before==tick,'sample started outside intended game tick')
    exact_controls(console,token,timeout,initial=initial)
    original=block_choice(console,START,token+'_ORIGINAL',timeout)
    landed=block_choice(console,LANDING,token+'_LANDING',timeout)
    count=count_entity(console,token+'_COUNT1',timeout)
    entity=None
    if count:
        console.send('execute in minecraft:overworld if entity '+SAND_SEL+' run say '+token+'_SAND_NBT')
        console.wait(marker(token+'_SAND_NBT'),timeout,'entity_sand_block_state')
        pos_text,pos=query_vec(console,'Pos',timeout);motion_text,motion=query_vec(console,'Motion',timeout)
        need(abs(pos[0]-8.5)<=1e-12 and abs(pos[2]-8.5)<=1e-12 and 200<=pos[1]<=206,'entity left bounded isolated column')
        need(abs(motion[0])<=1e-12 and abs(motion[2])<=1e-12,'unexpected horizontal sand motion')
        entity={'block_state':SAND,'position_decimal':pos_text,'motion_decimal':motion_text,
                'position':pos,'motion':motion}
    again=count_entity(console,token+'_COUNT2',timeout)
    after=query_time(console,timeout)
    need(count==again and after==before==tick,'entity count or game time changed during frozen sample')
    need(int(original)+int(landed)+count==1,'single sand conservation failed')
    return {'token':token,'game_time':tick,'game_time_before':before,'game_time_after':after,
            'floor_verified':True,'support_present':initial,'intermediate_air_verified':True,
            'original_sand':original,'landing_sand':landed,'entity_count':count,'entity_count_rechecked':again,'entity':entity}

def set_block(console,p,b,timeout):
    console.send('setblock '+' '.join(map(str,p))+' '+b)
    console.wait(INFO+r'Changed the block at '+', '.join(map(str,p))+r'\.?\s*$',timeout,'sand_setblock_ack')

def setup(console,timeout):
    console.send('forceload add -16 -16 31 31')
    console.wait(INFO+r'Marked 9 chunks in minecraft:overworld from \[-1, -1\] to \[1, 1\] to be force loaded\s*$',timeout,'sand_force_load')
    pre=sprint(console,40,timeout);fills=[]
    for y in range(176,224,8):
        console.send(f'fill -16 {y} -16 31 {y+7} 31 minecraft:air')
        m=console.wait(FILL_ACK,timeout,'sand_clear_slab')
        n=0 if m[1] is None else int(m[1]);need(0<=n<=18432,'unexpected clear count');fills.append(n)
    for p,b in ((FLOOR,STONE),(SUPPORT,STONE),(START,SAND)):set_block(console,p,b,timeout)
    initialize_count(console,timeout)
    settle=sprint(console,40,timeout)
    return {'preload':pre,'settle':settle,'clear_changed_blocks_per_slab':fills}

def final_predicate(console,token,timeout):
    exact_controls(console,token,timeout)
    console.send(state_predicate([(START,AIR),(LANDING,SAND)],token+'_BLOCKS'))
    console.wait(marker(token+'_BLOCKS'),timeout,'sand_final_blocks')
    need(count_entity(console,token+'_COUNT',timeout)==0,'falling entity remains after settlement')
    return {'blocks_verified':True,'entity_count':0}

def timeline(console,timeout,r):
    r['setup']=setup(console,timeout);r['freeze']=freeze(console,timeout);start=r['freeze']['stable_game_time']
    r['initial']=observe(console,'MCHEADLESS_FALL_INITIAL',start,timeout,initial=True)
    need(r['initial']['original_sand'] and not r['initial']['landing_sand'] and r['initial']['entity_count']==0,'sand initial state differs')
    need(stable_time(console,timeout,start)==start,'support command not frozen')
    set_block(console,SUPPORT,AIR,timeout);after=query_time(console,timeout)
    need(after==start,'support removal advanced time')
    r['support_removal']={'game_time_before':start,'game_time_after':after,'response':'Changed the block at 8, 204, 8'}
    samples=[];r['samples']=samples;now=start;spawn=None;landing=None
    for offset in range(MAX_STEPS+1):
        step=None
        if offset:step=one_tick(console,now,timeout);now=step['after_game_time']
        s=observe(console,'MCHEADLESS_FALL_STEP_'+str(offset),now,timeout);s['offset_ticks']=offset
        if step:s['step']=step
        samples.append(s)
        if s['entity_count']:
            need(landing is None,'entity respawned after landing')
            if spawn is None:spawn=offset
        if s['original_sand']:need(spawn is None and landing is None,'original sand reappeared')
        if s['landing_sand']:
            need(spawn is not None,'sand landed without observed falling entity')
            if landing is None:landing=offset
        if landing is not None:
            need(s['landing_sand'] and s['entity_count']==0,'landed sand did not remain stable')
            if offset>=landing+2:break
    r['first_entity_offset_ticks']=spawn;r['first_landing_offset_ticks']=landing
    need(spawn is not None and landing is not None and landing>spawn and samples[-1]['offset_ticks']>=landing+2,'no bounded complete spawn/fall/land timeline')
    console.send('tick unfreeze');r['unfreeze_response']=console.wait(UNFREEZE,timeout,'sand_tick_unfreeze')['message']
    r['post_unfreeze_settle']=sprint(console,20,timeout);r['final_predicate']=final_predicate(console,'MCHEADLESS_FALL_FINAL',timeout)

def audit_saved(work,phase):
    region=Path(work)/'smoke-world'/'region';expected={FLOOR:STONE,LANDING:SAND};cells=nonair=0
    for cz in range(-1,2):
        for cx in range(-1,2):
            parts=parse_chunk(read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz),cx,cz)
            for sy in range(11,14):
                b=parts.get(sy);need(b is not None,'missing closed falling sand margin section')
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16)
                    v=b.entries[b.index_at(i)];want=expected.get(p,AIR)
                    need(v['id']==want and v['properties']=={},'closed falling sand margin mismatch at '+str(p));cells+=1;nonair+=want!=AIR
    need(cells==110592 and nonair==2,'incomplete falling sand margin audit');section=export_section(region,ORIGIN)
    for i,j in enumerate(section['states']):
        p=(i%16,192+i//256,(i//16)%16);v=section['palette'][j]
        need(v['id']==expected.get(p,AIR) and v['properties']=={},'closed falling sand target differs')
    path=Path(work)/f'falling-sand-private-{phase}-x0-y192-z0.json';raw=json.dumps(section,ensure_ascii=True,separators=(',',':')).encode()
    need(len(raw)<=512*1024,'falling sand private section too large')
    fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,'wb')as f:f.write(raw)
    return {'phase':phase,'target_cells_verified':4096,'margin_block_cells_verified':cells,'non_air':nonair,
            'landed_sand':True,'snapshot_file':path.name,'sha256':hashlib.sha256(raw).hexdigest()}

def run(args,result,*,test_pin=None):
    work,argv=prepare(args,result,test_pin)
    result.update(fixture='falling-sand-temporal',official_tick_docs=DOC_URL,
        geometry={'origin':list(ORIGIN),'margin_origin':list(CLEAR_MIN),'margin_dimensions':[48]*3,
                  'floor':list(FLOOR),'landing':list(LANDING),'temporary_support':list(SUPPORT),'original':list(START),
                  'entity_scope':'falling_block entities in controlled overworld 48^3 volume'},runs=[])
    for phase in ('temporal','restart'):
        r={'phase':phase};result['runs'].append(r);console=Console(argv,work,phase)
        try:
            r.update(console.ready(args.ready_timeout));r['ready']=True
            if phase=='temporal':r['timeline']={};timeline(console,args.command_timeout,r['timeline'])
            else:
                console.send('forceload add -16 -16 31 31');r['settle']=sprint(console,20,args.command_timeout)
                r['restart_predicate']=final_predicate(console,'MCHEADLESS_FALL_RESTART',args.command_timeout)
            console.send('save-all flush');console.wait(INFO+r'Saved the game\s*$',args.command_timeout,'sand_save');r['save_flush']=True
            r['exit_code']=console.stop(args.command_timeout)
        finally:console.cleanup()
        if test_pin is None:r['saved_state']=audit_saved(work,phase)
        else:r['saved_state_skipped']='synthetic protocol fixture has no Anvil data'
    if sys.platform=='linux':result['peak_child_rss_kib']=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    result['status']='pass'

def main(argv=None,*,test_pin=None):
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--jar',type=Path,required=True);p.add_argument('--work-dir',type=Path,required=True)
    p.add_argument('--expected-sha1',default=OFFICIAL_SHA1);p.add_argument('--java',default='java');p.add_argument('--accept-eula',action='store_true')
    p.add_argument('--ready-timeout',type=bounded_int(1,600),default=180);p.add_argument('--command-timeout',type=bounded_int(1,180),default=30)
    p.add_argument('--heap-mib',type=bounded_int(512,4096),default=1024)
    a=p.parse_args(argv);r={'schema_version':1,'status':'failed','scope':'dedicated_server_no_players_no_rendering'}
    try:run(a,r,test_pin=test_pin)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError) as e:r['error']=str(e)[:1000]
    except KeyboardInterrupt:r['error']='interrupted'
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r['status']=='pass' else 1
if __name__=='__main__':raise SystemExit(main())
