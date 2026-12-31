#!/usr/bin/env python3
"""Pinned ordinary east piston, one stone, exact frozen transition observations.
Observe actual moving blocks + bounded typed moving-piston BE data; never
infer unobserved intra-tick ordering. Closed settled block/entity proof.
"""
import argparse,hashlib,json,math,os,re,resource,subprocess,sys,time
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from anvil_probe import ProbeError,Reader,require,read_region,parse_chunk,export_section,id_ok
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import need,freeze,stable_time,one_tick,query_time,UNFREEZE,DOC_URL
from furnace_timing_fixture import top_fields
from hopper_timing_fixture import FILL_ACK,ascii_string

ORIGIN=(0,192,0);MIN=(-16,176,-16);MAX=(31,223,31);BASE=(8,201,8);FRONT=(9,201,8);TARGET=(10,201,8);SOURCE=(7,201,8)
AIR='minecraft:air';STONE='minecraft:stone';POWER='minecraft:redstone_block';PISTON='minecraft:piston';HEAD='minecraft:piston_head';MOVING='minecraft:moving_piston'
STATES={'air':(AIR,{}),'stone':(STONE,{}),'piston_retracted':(PISTON,{'extended':'false','facing':'east'}),'piston_extended':(PISTON,{'extended':'true','facing':'east'}),'moving':(MOVING,{'facing':'east','type':'normal'}),'head_full':(HEAD,{'facing':'east','short':'false','type':'normal'}),'head_short':(HEAD,{'facing':'east','short':'true','type':'normal'})}
ROLES={'base':BASE,'front':FRONT,'target':TARGET};MAX_PHASE_STEPS=20


def state_string(code):
    ident,props=STATES[code];return ident+('['+','.join(k+'='+v for k,v in props.items())+']'if props else '')

def choose_state(console,p,token,timeout):
    for code in STATES:console.send(state_predicate([(p,state_string(code))],token+'_'+code))
    console.send('say '+token+'_END');pat=re.compile(INFO+r'(?:\[Not Secure\]\s+)?\[Server\]\s+'+re.escape(token)+r'_('+'|'.join(STATES)+r'|END)\s*$');seen=[];deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        v=console.wait(pat,max(.05,deadline-time.monotonic()),'piston_state_choice')[1]
        if v=='END':break
        seen.append(v);need(len(seen)<=1,'ambiguous piston block states')
    else:raise Failure('piston predicate barrier absent')
    need(len(seen)==1,'unrecognized or absent piston block state');return seen[0]

def parse_moving_be(text,p):
    """Whitelist exact observed-capable moving-piston NBT schema. No generic
    SNBT evaluation; unknown forms are explicit unverified observations."""
    fields=top_fields(text)
    for k,v in zip(('x','y','z'),p):need(fields.get(k)==str(v),'moving BE position not exact')
    need(fields.get('id')=='"minecraft:piston"','moving BE id not exact')
    for k in ('extending','source'):need(fields.get(k) in ('0b','1b'),'moving BE byte boolean missing')
    # Actual 1.21.8 first local run emitted byte-tag 5b (not int).
    rawf=fields.get('facing');need(type(rawf)is str and re.fullmatch(r'[0-5]b',rawf)is not None,'moving BE facing byte missing');need(fields.get('components')=='{}','moving BE components not explicitly empty')
    rawp=fields.get('progress');need(type(rawp)is str and re.fullmatch(r'[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?f',rawp)is not None,'moving BE float progress missing')
    progress=float(rawp[:-1]);need(math.isfinite(progress)and 0<=progress<=1,'moving BE progress outside bound')
    block=fields.get('blockState');need(type(block)is str,'moving BE blockState not present');b=top_fields(block);need(set(b)in ({'Name'},{'Name','Properties'}),'ambiguous moved state keys')
    name=b.get('Name');need(name in ('"minecraft:stone"','"minecraft:piston_head"','"minecraft:piston"','"minecraft:air"'),'unknown moved block state id');name=name[1:-1];props={}
    if 'Properties'in b:
        pfields=top_fields(b['Properties'])
        for k,v in pfields.items():need(re.fullmatch(r'"[a-z0-9_]+"',v)is not None,'invalid moved state property string');props[k]=v[1:-1]
    allowed=[(ident,pr)for ident,pr in STATES.values()if ident not in (MOVING,)]
    need((name,props)in allowed,'unsupported moved state exact properties')
    return {'id':'minecraft:piston','position':list(p),'facing':int(rawf[:-1]),'facing_tag':'byte','extending':fields['extending']=='1b','source':fields['source']=='1b','boolean_tag':'byte','progress_decimal':rawp[:-1],'progress_tag':'float','progress':progress,'moved_state':{'id':name,'properties':props}}

def query_moving(console,p,timeout):
    pat=re.compile(INFO+r'(?:The block at )?'+', '.join(map(str,p))+r' has the following block data: (.{1,2048}?)\s*$')
    console.send('data get block '+' '.join(map(str,p)));a=console.wait(pat,timeout,'moving_piston_full_data')[1]
    console.send('data get block '+' '.join(map(str,p)));b=console.wait(pat,timeout,'moving_piston_full_data_recheck')[1]
    try:
        x=parse_moving_be(a,p);y=parse_moving_be(b,p);need(x==y,'moving BE values changed during frozen sample')
        return {'status':'typed_verified','contents_rechecked':True,'data':x}
    except Failure as e:return {'status':'unverified','reason':str(e)[:160]}

def observe(console,token,tick,on,timeout):
    before=query_time(console,timeout);need(before==tick,'piston sample not at intended frozen time')
    console.send(state_predicate([(SOURCE,POWER if on else AIR)],token+'_SOURCE'));console.wait(marker(token+'_SOURCE'),timeout,'piston_source_predicate');positions={}
    for role,p in ROLES.items():
        code=choose_state(console,p,token+'_'+role,timeout);positions[role]={'position':list(p),'state':code,'moving_be':query_moving(console,p,timeout)if code=='moving'else None}
    after=query_time(console,timeout);need(after==before==tick,'piston game time changed during sample')
    return {'token':token,'game_time':tick,'game_time_before':before,'game_time_after':after,'source_on':on,'source_predicate_verified':True,'positions':positions}

def codes(s):return tuple(s['positions'][k]['state']for k in ROLES)

def set_block(console,p,b,timeout):
    console.send('setblock '+' '.join(map(str,p))+' '+b);console.wait(INFO+r'Changed the block at '+', '.join(map(str,p))+r'\.?\s*$',timeout,'piston_setblock_ack')

def setup(console,timeout):
    console.send('forceload add -16 -16 31 31');console.wait(INFO+r'Marked 9 chunks in minecraft:overworld from \[-1, -1\] to \[1, 1\] to be force loaded\s*$',timeout,'piston_force_load');pre=sprint(console,40,timeout);clears=[]
    for y in range(176,224,8):
        console.send(f'fill -16 {y} -16 31 {y+7} 31 minecraft:air');m=console.wait(FILL_ACK,timeout,'piston_clear_slab');v=0 if m[1]is None else int(m[1]);need(0<=v<=18432,'unexpected piston clear count');clears.append(v)
    set_block(console,BASE,state_string('piston_retracted'),timeout);set_block(console,FRONT,STONE,timeout)
    return {'preload':pre,'settle':sprint(console,40,timeout),'clear_changed_blocks_per_slab':clears}

def power(console,on,tick,timeout):
    need(stable_time(console,timeout,tick)==tick,'piston source change not stably frozen');set_block(console,SOURCE,POWER if on else AIR,timeout);after=query_time(console,timeout);need(after==tick,'piston source command advanced time');return {'source_on':on,'game_time_before':tick,'game_time_after':after,'response':'Changed the block at 7, 201, 8'}

def phase(console,prefix,on,now,base,timeout,arr,want):
    settled_offset=None;moving_offsets=[]
    for off in range(MAX_PHASE_STEPS+1):
        step=None
        if off:step=one_tick(console,now,timeout);now=step['after_game_time']
        s=observe(console,'MCHEADLESS_PISTON_'+prefix+'_'+str(off),now,on,timeout);s.update(phase_offset_ticks=off,offset_ticks=now-base)
        if step:s['step']=step
        arr.append(s);c=codes(s)
        if 'moving'in c:moving_offsets.append(off)
        if c==want and settled_offset is None:settled_offset=off
        if settled_offset is not None:
            need(c==want,'piston settled state reverted')
            if off>=settled_offset+2:break
    need(settled_offset is not None and arr[-1]['phase_offset_ticks']>=settled_offset+2,'piston phase did not settle in observation bound')
    need(moving_offsets,'no actual moving piston state observed in phase')
    return now,settled_offset,moving_offsets

def final_check(s):need(codes(s)==('piston_retracted','air','stone')and s['source_on']is False,'final non-sticky piston did not leave pushed stone')

def timeline(console,timeout,r):
    r['setup']=setup(console,timeout);r['freeze']=freeze(console,timeout);base=r['freeze']['stable_game_time'];initial=observe(console,'MCHEADLESS_PISTON_INITIAL',base,False,timeout);need(codes(initial)==('piston_retracted','stone','air'),'unexpected initial piston state');r['initial']=initial
    r['power_on']=power(console,True,base,timeout);r['extension_samples']=[];now,off,moves=phase(console,'EXTEND',True,base,base,timeout,r['extension_samples'],('piston_extended','head_full','stone'));r['first_extended_settled_phase_offset_ticks']=off;r['extension_moving_phase_offsets_ticks']=moves
    r['power_off']=power(console,False,now,timeout);r['retraction_samples']=[];now,off,moves=phase(console,'RETRACT',False,now,base,timeout,r['retraction_samples'],('piston_retracted','air','stone'));r['first_retracted_settled_phase_offset_ticks']=off;r['retraction_moving_phase_offsets_ticks']=moves
    moving=[v['moving_be']for s in r['extension_samples']+r['retraction_samples']for v in s['positions'].values()if v['state']=='moving'];r['moving_be_samples']=len(moving);r['moving_be_typed_verified_samples']=sum(v['status']=='typed_verified'for v in moving);r['moving_be_complete']=all(v['status']=='typed_verified'for v in moving)
    console.send('tick unfreeze');r['unfreeze_response']=console.wait(UNFREEZE,timeout,'piston_unfreeze')['message'];r['post_unfreeze_settle']=sprint(console,20,timeout);r['final_freeze']=freeze(console,timeout);final=observe(console,'MCHEADLESS_PISTON_FINAL',r['final_freeze']['stable_game_time'],False,timeout);final_check(final);r['final']=final

# No resting block entities are expected in the controlled high-air box.
# Strictly parse all entity positions/identity in the requested closed chunk.
def require_empty_margin_entities(data,cx,cz):
    r=Reader(data);require(r.u8()==10,'invalid_nbt_root');r.string();coords={};version=None;status=None;seen_be=False
    for typ,k in r.compound(1):
        if k in(b'xPos',b'zPos'):require(typ==3 and k not in coords,'bad_piston_entity_chunk_pos');coords[k]=r.i32()
        elif k==b'DataVersion':require(typ==3 and version is None,'bad_piston_data_version');version=r.i32()
        elif k==b'Status':require(typ==8 and status is None,'bad_piston_chunk_status');status=ascii_string(r)
        elif k==b'block_entities':
            require(typ==9 and not seen_be,'bad_piston_block_entities_tag');seen_be=True;kind=r.u8();n=r.length();require((kind==0 and n==0)or kind==10,'bad_piston_block_entities_list');require(n<=4096,'piston_entity_count_limit')
            for _ in range(n):
                vals={};keys=set()
                for t,key in r.compound(3):
                    require(key not in keys,'duplicate_piston_entity_key');keys.add(key)
                    if key in(b'x',b'y',b'z'):require(t==3,'bad_piston_entity_coordinate');vals[key]=r.i32()
                    elif key==b'id':require(t==8,'bad_piston_entity_id');vals[key]=ascii_string(r)
                    else:r.skip(t,4)
                require(all(k in vals for k in(b'x',b'y',b'z',b'id')),'missing_piston_entity_identity');p=tuple(vals[k]for k in(b'x',b'y',b'z'));require(id_ok(vals[b'id'])and p[0]//16==cx and p[2]//16==cz,'bad_piston_entity_identity');require(not all(lo<=v<=hi for lo,v,hi in zip(MIN,p,MAX)),'unexpected_resting_margin_block_entity')
        else:r.skip(typ,2)
    require(r.pos==len(r.data)and coords=={b'xPos':cx,b'zPos':cz}and version==4440 and status=='minecraft:full'and seen_be,'bad_pinned_full_piston_entity_chunk')

def audit_saved(work,phase):
    region=Path(work)/'smoke-world'/'region';expected={BASE:STATES['piston_retracted'],TARGET:STATES['stone']};cells=nonair=0
    for cz in range(-1,2):
        for cx in range(-1,2):
            raw=read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz);parts=parse_chunk(raw,cx,cz);require_empty_margin_entities(raw,cx,cz)
            for sy in range(11,14):
                b=parts.get(sy);need(b is not None,'missing piston margin section')
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16);v=b.entries[b.index_at(i)];want=expected.get(p,(AIR,{}));need((v['id'],v['properties'])==want,'closed piston state mismatch '+str(p));cells+=1;nonair+=want[0]!=AIR
    need(cells==110592 and nonair==2,'incomplete closed piston margin');sec=export_section(region,ORIGIN)
    for i,j in enumerate(sec['states']):
        p=(i%16,192+i//256,(i//16)%16);v=sec['palette'][j];need((v['id'],v['properties'])==expected.get(p,(AIR,{})),'closed piston target mismatch')
    sec['block_entities']=[];path=Path(work)/f'piston-private-{phase}-x0-y192-z0.json';raw=json.dumps(sec,ensure_ascii=True,separators=(',',':')).encode();need(len(raw)<=512*1024,'piston snapshot exceeds bound');fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,'wb')as f:f.write(raw)
    return {'phase':phase,'target_cells_verified':4096,'margin_block_cells_verified':cells,'non_air':nonair,'margin_block_entities_verified_empty':True,'snapshot_file':path.name,'sha256':hashlib.sha256(raw).hexdigest()}

def run(args,result,*,test_pin=None):
    work,argv=prepare(args,result,test_pin);result.update(fixture='ordinary-piston-temporal',official_tick_docs=DOC_URL,geometry={'origin':list(ORIGIN),'margin_origin':list(MIN),'margin_dimensions':[48]*3,'base':list(BASE),'front':list(FRONT),'target':list(TARGET),'power_source':list(SOURCE),'piston_facing':'east','piston_type':'ordinary','pushed_block':STONE,'power_block':POWER},runs=[])
    for phase in ('temporal','restart'):
        r={'phase':phase};result['runs'].append(r);console=Console(argv,work,phase)
        try:
            r.update(console.ready(args.ready_timeout));r['ready']=True
            if phase=='temporal':r['timeline']={};timeline(console,args.command_timeout,r['timeline']);result['moving_be_complete']=r['timeline']['moving_be_complete']
            else:
                console.send('forceload add -16 -16 31 31');r['settle']=sprint(console,20,args.command_timeout);r['freeze']=freeze(console,args.command_timeout);s=observe(console,'MCHEADLESS_PISTON_RESTART',r['freeze']['stable_game_time'],False,args.command_timeout);final_check(s);r['restart']=s
            console.send('save-all flush');console.wait(INFO+r'Saved the game\s*$',args.command_timeout,'piston_save');r['save_flush']=True;r['exit_code']=console.stop(args.command_timeout)
        finally:console.cleanup()
        if test_pin is None:r['saved_state']=audit_saved(work,phase)
        else:r['saved_state_skipped']='synthetic protocol fixture has no Anvil data'
    if sys.platform=='linux':result['peak_child_rss_kib']=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    result['status']='pass'if result['moving_be_complete']else 'partial_moving_be'

def main(argv=None,*,test_pin=None):
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--jar',type=Path,required=True);p.add_argument('--work-dir',type=Path,required=True);p.add_argument('--expected-sha1',default=OFFICIAL_SHA1);p.add_argument('--java',default='java');p.add_argument('--accept-eula',action='store_true');p.add_argument('--ready-timeout',type=bounded_int(1,600),default=180);p.add_argument('--command-timeout',type=bounded_int(1,180),default=60);p.add_argument('--heap-mib',type=bounded_int(512,4096),default=1024);a=p.parse_args(argv);r={'schema_version':1,'status':'failed','scope':'dedicated_server_no_players_no_rendering'}
    try:run(a,r,test_pin=test_pin)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError)as e:r['error']=str(e)[:1000]
    except KeyboardInterrupt:r['error']='interrupted'
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r['status']=='pass'else 1
if __name__=='__main__':raise SystemExit(main())
