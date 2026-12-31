#!/usr/bin/env python3
"""Pinned vanilla 1.21.8 isolated hopper -> chest item-transfer reference.
Strict frozen gametime, typed one-stack Items and hopper cooldown queries,
source drains naturally, exact conservation, closed block/BE storage audit.
No player/client/assets, no untrusted arbitrary NBT/SNBT evaluation.
"""
import argparse,hashlib,json,os,re,resource,subprocess,sys
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from anvil_probe import ProbeError,Reader,require,read_region,parse_chunk,export_section,id_ok
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import need,freeze,stable_time,one_tick,query_time,UNFREEZE,DOC_URL

ORIGIN=(0,192,0);CLEAR_MIN=(-16,176,-16);CLEAR_MAX=(31,223,31)
HOPPER=(8,201,8);CHEST=(9,201,8);FLOORS=((8,200,8),(9,200,8));STONE='minecraft:stone';AIR='minecraft:air'
HOPPER_ID='minecraft:hopper';CHEST_ID='minecraft:chest';ITEM='minecraft:stone';N=4;MAX_STEPS=80
HOPPER_PROPS={'enabled':'true','facing':'east'};CHEST_PROPS={'facing':'north','type':'single','waterlogged':'false'}
HOPPER_STATE=HOPPER_ID+'[enabled=true,facing=east]';CHEST_STATE=CHEST_ID+'[facing=north,type=single,waterlogged=false]'
FILL_ACK=re.compile(INFO+r'(?:No blocks were filled|Successfully filled ([0-9]+) block(?:s|\(s\))?)\.?\s*$')
ITEM_SLOT=re.compile(r'Slot\s*:\s*(0|[1-9][0-9]?)b\Z');ITEM_COUNT=re.compile(r'count\s*:\s*(0|[1-9][0-9]?)\Z');ITEM_ID=re.compile(r'id\s*:\s*"minecraft:stone"\Z')

def xyz(p):return ' '.join(map(str,p))
def coords(p):return ', '.join(map(str,p))

def parse_items_snbt(text):
    """Tiny whitelist grammar: [] or exactly one plain vanilla stone stack.
    Slot byte, count int, id string; key order arbitrary, no extra/components.
    Never accept duplicate keys, slots, multiple stacks, untyped coercion.
    """
    need(type(text)is str and len(text)<=512,'Items SNBT exceeds fixed bound')
    text=text.strip()
    if text=='[]':return []
    m=re.fullmatch(r'\[\s*\{([^{}\[\]]{1,400})\}\s*\]',text)
    need(m is not None,'ambiguous or unsupported Items list shape')
    vals={}
    for field in m[1].split(','):
        field=field.strip();s=ITEM_SLOT.fullmatch(field);c=ITEM_COUNT.fullmatch(field);i=ITEM_ID.fullmatch(field)
        if s:key,val='slot',int(s[1])
        elif c:key,val='count',int(c[1])
        elif i:key,val='id',ITEM
        else:raise Failure('unexpected typed stone stack field')
        need(key not in vals,'duplicate Items stack field');vals[key]=val
    need(set(vals)=={'slot','count','id'} and vals['slot']==0 and 1<=vals['count']<=N,'invalid fixed fixture stone stack')
    return [vals]

def parse_cooldown(text):
    need(type(text)is str and re.fullmatch(r'-?(?:0|[1-9][0-9]{0,2})',text) is not None,'invalid typed TransferCooldown integer')
    val=int(text);need(-1<=val<=80,'TransferCooldown outside fixture bound');return val

def data_get(console,p,field,timeout):
    need(p in (HOPPER,CHEST) and field in ('Items','TransferCooldown'),'invalid fixed data query')
    console.send('data get block '+xyz(p)+' '+field)
    pattern=re.compile(INFO+r'(?:The block at )?'+re.escape(coords(p))+r' has the following block data: (.{1,600}?)\s*$')
    return console.wait(pattern,timeout,'hopper_'+field)[1]

def read_items(console,p,timeout):return parse_items_snbt(data_get(console,p,'Items',timeout))
def cooldown(console,timeout):return parse_cooldown(data_get(console,HOPPER,'TransferCooldown',timeout))

def controls(console,token,timeout):
    console.send(state_predicate([(FLOORS[0],STONE),(FLOORS[1],STONE),(HOPPER,HOPPER_STATE),(CHEST,CHEST_STATE),((8,202,8),AIR),((9,202,8),AIR)],token+'_CONTROLS'))
    console.wait(marker(token+'_CONTROLS'),timeout,'hopper_controls')

def contents(console,timeout):
    h=read_items(console,HOPPER,timeout);c=read_items(console,CHEST,timeout);cd=cooldown(console,timeout)
    return {'hopper_items':h,'chest_items':c,'hopper_count':sum(s['count']for s in h),'chest_count':sum(s['count']for s in c),'transfer_cooldown':cd}

def observe(console,token,tick,timeout,total):
    before=query_time(console,timeout);need(before==tick,'hopper sample started outside intended frozen time')
    controls(console,token,timeout);a=contents(console,timeout);b=contents(console,timeout);after=query_time(console,timeout)
    need(a==b and after==before==tick,'hopper contents/cooldown or clock changed during frozen sample')
    need(a['hopper_count']+a['chest_count']==total,'hopper/chest item conservation failed')
    return {'token':token,'game_time':tick,'game_time_before':before,'game_time_after':after,
            'controls_verified':True,'contents_rechecked':True,**a}

def set_block(console,p,b,timeout):
    console.send('setblock '+xyz(p)+' '+b);console.wait(INFO+r'Changed the block at '+re.escape(coords(p))+r'\.?\s*$',timeout,'hopper_setblock_ack')

def setup(console,timeout):
    console.send('forceload add -16 -16 31 31');console.wait(INFO+r'Marked 9 chunks in minecraft:overworld from \[-1, -1\] to \[1, 1\] to be force loaded\s*$',timeout,'hopper_force_load')
    pre=sprint(console,40,timeout);fills=[]
    for y in range(176,224,8):
        console.send(f'fill -16 {y} -16 31 {y+7} 31 minecraft:air');m=console.wait(FILL_ACK,timeout,'hopper_clear_slab')
        val=0 if m[1]is None else int(m[1]);need(0<=val<=18432,'unexpected clear count');fills.append(val)
    for p,b in ((FLOORS[0],STONE),(FLOORS[1],STONE),(CHEST,CHEST_STATE),(HOPPER,HOPPER_STATE)):set_block(console,p,b,timeout)
    return {'preload':pre,'settle':sprint(console,40,timeout),'clear_changed_blocks_per_slab':fills}

def final_predicate(console,token,timeout):
    controls(console,token,timeout);a=contents(console,timeout)
    need(a['hopper_count']==0 and a['chest_count']==N,'final/restart storage content mismatch')
    return {'controls_verified':True,**a}

def timeline(console,timeout,r):
    r['setup']=setup(console,timeout);r['freeze']=freeze(console,timeout);start=r['freeze']['stable_game_time']
    r['initial']=observe(console,'MCHEADLESS_HOPPER_INITIAL',start,timeout,0)
    need(stable_time(console,timeout,start)==start,'insert command not frozen')
    cmd='item replace block '+xyz(HOPPER)+' container.0 with '+ITEM+' '+str(N)
    console.send(cmd)
    # The ordered marker acknowledges command-processing order, not success.
    # Actual inserted item count/name/slot is checked in offset-zero sample.
    console.send('say MCHEADLESS_HOPPER_INSERTED_BARRIER');console.wait(marker('MCHEADLESS_HOPPER_INSERTED_BARRIER'),timeout,'insert_barrier')
    after=query_time(console,timeout);need(after==start,'time changed during insertion')
    r['insertion']={'request':cmd,'ordered_barrier_verified':True,'game_time_before':start,'game_time_after':after}
    samples=[];r['samples']=samples;now=start;transfer_ticks=[];drained=None;last=0
    r['observed_transfer_offsets_ticks']=transfer_ticks
    for off in range(MAX_STEPS+1):
        step=None
        if off:step=one_tick(console,now,timeout);now=step['after_game_time']
        sample=observe(console,'MCHEADLESS_HOPPER_STEP_'+str(off),now,timeout,N);sample['offset_ticks']=off
        if step:sample['step']=step
        samples.append(sample)
        if off==0:need(sample['hopper_count']==N and sample['chest_count']==0,'frozen insertion not confirmed')
        diff=sample['chest_count']-last;need(diff in (0,1),'non-monotonic or >one-item transfer in isolated hopper');last=sample['chest_count']
        if diff:transfer_ticks.append(off)
        if sample['hopper_count']==0:
            if drained is None:drained=off
        if drained is not None:
            need(sample['hopper_count']==0 and sample['chest_count']==N,'storage changed after drain')
            if off>=drained+2:break
    r['first_drained_offset_ticks']=drained
    need(drained is not None and len(transfer_ticks)==N and samples[-1]['offset_ticks']>=drained+2,'hopper did not fully drain in bounded timeline')
    console.send('tick unfreeze');r['unfreeze_response']=console.wait(UNFREEZE,timeout,'hopper_unfreeze')['message']
    r['post_unfreeze_settle']=sprint(console,20,timeout);r['final_predicate']=final_predicate(console,'MCHEADLESS_HOPPER_FINAL',timeout)

# Closed Anvil NBT block entity storage reader, separate from shared parser.
def ascii_string(r):
    try:return r.string().decode('ascii')
    except UnicodeError:raise ProbeError('invalid_block_entity_string')from None

def read_saved_items(raw,tag):
    require(tag==9,'invalid_saved_items_tag');r=Reader(raw);typ=r.u8();n=r.length()
    require((typ==0 and n==0)or typ==10,'invalid_saved_items_list_type');require(n<=1,'unexpected_multiple_saved_item_stacks');out=[]
    for _ in range(n):
        fields={}
        for t,k in r.compound(2):
            require(k not in fields,'duplicate_saved_item_field')
            if k==b'Slot':require(t==1,'invalid_saved_slot_tag');v=r.i8()
            elif k==b'count':require(t==3,'invalid_saved_count_tag');v=r.i32()
            elif k==b'id':require(t==8,'invalid_saved_item_id_tag');v=ascii_string(r)
            else:raise ProbeError('unexpected_saved_item_field')
            fields[k]=v
        require(set(fields)=={b'Slot',b'count',b'id'} and fields[b'Slot']==0 and 1<=fields[b'count']<=N and fields[b'id']==ITEM,'unexpected_saved_stone_stack')
        out.append({'slot':fields[b'Slot'],'count':fields[b'count'],'id':fields[b'id']})
    require(r.pos==len(r.data),'trailing_saved_items');return out

def read_block_entities(data,cx,cz):
    r=Reader(data);require(r.u8()==10,'invalid_nbt_root');r.string();coords_seen={};version=None;status=None;seen_be=False;target={}
    for typ,k in r.compound(1):
        if k in (b'xPos',b'zPos'):
            require(typ==3 and k not in coords_seen,'invalid_entity_chunk_coord');coords_seen[k]=r.i32()
        elif k==b'DataVersion':require(typ==3 and version is None,'bad_entity_data_version');version=r.i32()
        elif k==b'Status':require(typ==8 and status is None,'bad_entity_chunk_status');status=ascii_string(r)
        elif k==b'block_entities':
            require(typ==9 and not seen_be,'invalid_block_entities_tag');seen_be=True;kind=r.u8();n=r.length()
            require((kind==0 and n==0)or kind==10,'invalid_block_entities_list');require(n<=4096,'block_entities_count_limit')
            for _ in range(n):
                values={};seen=set();payloads={}
                for t,key in r.compound(3):
                    require(key not in seen,'duplicate_block_entity_field');seen.add(key)
                    if key in (b'x',b'y',b'z'):require(t==3,'invalid_block_entity_pos');values[key]=r.i32()
                    elif key==b'id':require(t==8,'invalid_block_entity_id');values[key]=ascii_string(r)
                    else:
                        a=r.pos;r.skip(t,4)
                        if key in (b'Items',b'TransferCooldown'):payloads[key]=(t,a,r.pos)
                require(all(k in values for k in (b'x',b'y',b'z',b'id')),'missing_block_entity_identity')
                p=(values[b'x'],values[b'y'],values[b'z']);ident=values[b'id'];require(id_ok(ident) and p[0]//16==cx and p[2]//16==cz,'invalid_block_entity_identity')
                if not all(lo<=v<=hi for lo,v,hi in zip(CLEAR_MIN,p,CLEAR_MAX)):continue
                require(p in (HOPPER,CHEST) and p not in target,'unexpected_margin_block_entity')
                require(ident==(HOPPER_ID if p==HOPPER else CHEST_ID) and b'LootTable' not in seen and b'LootTableSeed' not in seen,'unexpected_fixture_block_entity')
                require(b'Items' in payloads,'missing_saved_items_not_inferred_empty');t,a,b=payloads[b'Items'];items=read_saved_items(r.data[a:b],t)
                cd=None
                if p==HOPPER:
                    require(b'TransferCooldown'in payloads,'missing_saved_transfer_cooldown');t,a,b=payloads[b'TransferCooldown'];require(t==3 and b-a==4,'bad_saved_transfer_cooldown_tag')
                    cd=Reader(r.data[a:b]).i32();require(-1<=cd<=80,'bad_saved_transfer_cooldown_value')
                else:require(b'TransferCooldown'not in payloads,'unexpected_chest_transfer_cooldown')
                target[p]={'id':ident,'position':list(p),'items':items,'transfer_cooldown':cd}
        else:r.skip(typ,2)
    require(r.pos==len(r.data) and coords_seen=={b'xPos':cx,b'zPos':cz},'bad_entity_chunk_coordinates_or_trailing');require(version==4440 and status=='minecraft:full' and seen_be,'missing_pinned_full_chunk_entity_metadata');return target

def audit_saved(work,phase):
    region=Path(work)/'smoke-world'/'region';expected={FLOORS[0]:(STONE,{}),FLOORS[1]:(STONE,{}),HOPPER:(HOPPER_ID,HOPPER_PROPS),CHEST:(CHEST_ID,CHEST_PROPS)}
    cells=nonair=0;be={}
    for cz in range(-1,2):
        for cx in range(-1,2):
            raw=read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz);parts=parse_chunk(raw,cx,cz)
            found=read_block_entities(raw,cx,cz);need(not (set(found)&set(be)),'duplicate block entity');be.update(found)
            for sy in range(11,14):
                b=parts.get(sy);need(b is not None,'missing closed hopper margin section')
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16);v=b.entries[b.index_at(i)];want=expected.get(p,(AIR,{}))
                    need((v['id'],v['properties'])==want,'closed hopper margin mismatch at '+str(p));cells+=1;nonair+=want[0]!=AIR
    need(cells==110592 and nonair==4 and set(be)=={HOPPER,CHEST},'incomplete hopper margin/block entity audit')
    need(be[HOPPER]['items']==[] and be[CHEST]['items']==[{'slot':0,'count':N,'id':ITEM}],'closed inventory conservation/content mismatch')
    section=export_section(region,ORIGIN)
    for i,j in enumerate(section['states']):
        p=(i%16,192+i//256,(i//16)%16);v=section['palette'][j];need((v['id'],v['properties'])==expected.get(p,(AIR,{})),'closed hopper target differs')
    section['block_entities']=[be[HOPPER],be[CHEST]];path=Path(work)/f'hopper-private-{phase}-x0-y192-z0.json';raw=json.dumps(section,ensure_ascii=True,separators=(',',':')).encode()
    need(len(raw)<=512*1024,'hopper private snapshot exceeds cap');fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,'wb')as f:f.write(raw)
    return {'phase':phase,'target_cells_verified':4096,'margin_block_cells_verified':cells,'non_air':nonair,'block_entities_verified':len(be),'hopper_count':0,'chest_count':N,'transfer_cooldown':be[HOPPER]['transfer_cooldown'],'snapshot_file':path.name,'sha256':hashlib.sha256(raw).hexdigest()}

def run(args,result,*,test_pin=None):
    work,argv=prepare(args,result,test_pin)
    result.update(fixture='hopper-chest-temporal',official_tick_docs=DOC_URL,
        geometry={'origin':list(ORIGIN),'margin_origin':list(CLEAR_MIN),'margin_dimensions':[48]*3,'floors':[list(p)for p in FLOORS],
                  'hopper':list(HOPPER),'hopper_properties':HOPPER_PROPS,'chest':list(CHEST),'chest_properties':CHEST_PROPS,'insert_item':ITEM,'insert_count':N},runs=[])
    for phase in ('temporal','restart'):
        r={'phase':phase};result['runs'].append(r);console=Console(argv,work,phase)
        try:
            r.update(console.ready(args.ready_timeout));r['ready']=True
            if phase=='temporal':r['timeline']={};timeline(console,args.command_timeout,r['timeline'])
            else:
                console.send('forceload add -16 -16 31 31');r['settle']=sprint(console,20,args.command_timeout)
                r['restart_predicate']=final_predicate(console,'MCHEADLESS_HOPPER_RESTART',args.command_timeout)
            console.send('save-all flush');console.wait(INFO+r'Saved the game\s*$',args.command_timeout,'hopper_save');r['save_flush']=True;r['exit_code']=console.stop(args.command_timeout)
        finally:console.cleanup()
        if test_pin is None:r['saved_state']=audit_saved(work,phase)
        else:r['saved_state_skipped']='synthetic protocol fixture has no Anvil data'
    if sys.platform=='linux':result['peak_child_rss_kib']=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    result['status']='pass'

def main(argv=None,*,test_pin=None):
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--jar',type=Path,required=True);p.add_argument('--work-dir',type=Path,required=True);p.add_argument('--expected-sha1',default=OFFICIAL_SHA1);p.add_argument('--java',default='java');p.add_argument('--accept-eula',action='store_true')
    p.add_argument('--ready-timeout',type=bounded_int(1,600),default=180);p.add_argument('--command-timeout',type=bounded_int(1,180),default=30);p.add_argument('--heap-mib',type=bounded_int(512,4096),default=1024)
    a=p.parse_args(argv);r={'schema_version':1,'status':'failed','scope':'dedicated_server_no_players_no_rendering'}
    try:run(a,r,test_pin=test_pin)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError)as e:r['error']=str(e)[:1000]
    except KeyboardInterrupt:r['error']='interrupted'
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r['status']=='pass' else 1
if __name__=='__main__':raise SystemExit(main())
