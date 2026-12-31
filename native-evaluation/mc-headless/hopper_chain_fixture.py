#!/usr/bin/env python3
"""Pinned vanilla two enabled east hoppers -> chest, exact frozen tick samples.
One original stack of four stones; per-edge observed inventory counts, no
intra-tick ordering inference. Closed typed block-entity storage evidence.
"""
import argparse,hashlib,json,os,re,resource,subprocess,sys
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from anvil_probe import ProbeError,Reader,require,read_region,parse_chunk,export_section,id_ok
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import need,freeze,stable_time,one_tick,query_time,UNFREEZE,DOC_URL
from hopper_timing_fixture import (parse_items_snbt,parse_cooldown,read_saved_items,ascii_string,FILL_ACK,HOPPER_ID,CHEST_ID,HOPPER_PROPS,CHEST_PROPS,HOPPER_STATE,CHEST_STATE,ITEM,N,AIR,STONE)

ORIGIN=(0,192,0);MIN=(-16,176,-16);MAX=(31,223,31);A=(8,201,8);B=(9,201,8);C=(10,201,8);FLOORS=((8,200,8),(9,200,8),(10,200,8));MAX_STEPS=96

def xyz(p):return ' '.join(map(str,p))
def coords(p):return ', '.join(map(str,p))

def read_data(console,p,field,timeout):
    need(p in (A,B,C)and(field=='Items'or field=='TransferCooldown'and p in(A,B)),'invalid fixed chain query')
    console.send('data get block '+xyz(p)+' '+field);pat=re.compile(INFO+r'(?:The block at )?'+re.escape(coords(p))+r' has the following block data: (.{1,600}?)\s*$')
    return console.wait(pat,timeout,'chain_'+field)[1]

def controls(console,token,timeout):
    console.send(state_predicate([(p,STONE)for p in FLOORS]+[(A,HOPPER_STATE),(B,HOPPER_STATE),(C,CHEST_STATE)]+[((x,202,8),AIR)for x in (8,9,10)],token+'_CONTROLS'))
    console.wait(marker(token+'_CONTROLS'),timeout,'chain_controls')

def contents(console,timeout):
    out={}
    for k,p in (('a',A),('b',B),('chest',C)):
        items=parse_items_snbt(read_data(console,p,'Items',timeout));out[k+'_items']=items;out[k+'_count']=sum(s['count']for s in items)
        if p!=C:out[k+'_cooldown']=parse_cooldown(read_data(console,p,'TransferCooldown',timeout))
    return out

def observe(console,token,tick,timeout,total):
    before=query_time(console,timeout);need(before==tick,'chain sample outside intended frozen tick');controls(console,token,timeout);a=contents(console,timeout);b=contents(console,timeout);after=query_time(console,timeout)
    need(a==b and before==after==tick,'chain contents/cooldowns or game time changed in sample');need(a['a_count']+a['b_count']+a['chest_count']==total,'chain conservation failed')
    return {'token':token,'game_time':tick,'game_time_before':before,'game_time_after':after,'controls_verified':True,'contents_rechecked':True,**a}

def set_block(console,p,b,timeout):
    console.send('setblock '+xyz(p)+' '+b);console.wait(INFO+r'Changed the block at '+re.escape(coords(p))+r'\.?\s*$',timeout,'chain_setblock_ack')

def setup(console,timeout):
    console.send('forceload add -16 -16 31 31');console.wait(INFO+r'Marked 9 chunks in minecraft:overworld from \[-1, -1\] to \[1, 1\] to be force loaded\s*$',timeout,'chain_force_load');pre=sprint(console,40,timeout);fills=[]
    for y in range(176,224,8):
        console.send(f'fill -16 {y} -16 31 {y+7} 31 minecraft:air');m=console.wait(FILL_ACK,timeout,'chain_clear_slab');v=0 if m[1]is None else int(m[1]);need(0<=v<=18432,'unexpected chain clear count');fills.append(v)
    # Placement order explicitly fixed, not a claim about internal tick order.
    for p in FLOORS:set_block(console,p,STONE,timeout)
    for p,block in ((C,CHEST_STATE),(A,HOPPER_STATE),(B,HOPPER_STATE)):set_block(console,p,block,timeout)
    return {'preload':pre,'settle':sprint(console,40,timeout),'clear_changed_blocks_per_slab':fills,'container_placement_order':['chest','a','b']}

def settled(s):
    need(s['a_count']==s['b_count']==0 and s['chest_count']==N and s['a_cooldown']==s['b_cooldown']==0,'settled chain contents/cooldowns mismatch')

def timeline(console,timeout,r):
    r['setup']=setup(console,timeout);r['freeze']=freeze(console,timeout);start=r['freeze']['stable_game_time'];r['initial']=observe(console,'MCHEADLESS_CHAIN_INITIAL',start,timeout,0)
    need(stable_time(console,timeout,start)==start,'chain insertion not frozen');cmd='item replace block 8 201 8 container.0 with minecraft:stone 4';console.send(cmd);console.send('say MCHEADLESS_CHAIN_INSERT_BARRIER');console.wait(marker('MCHEADLESS_CHAIN_INSERT_BARRIER'),timeout,'chain_insert_barrier');after=query_time(console,timeout);need(after==start,'chain insert advanced time');r['insertion']={'request':cmd,'ordered_barrier_verified':True,'game_time_before':start,'game_time_after':after}
    samples=[];r['samples']=samples;now=start;last_a=N;last_b=0;last_c=0;to_b=[];to_c=[];same=[];drained=None;a_empty=None
    r['observed_a_out_offsets_ticks']=to_b;r['observed_chest_in_offsets_ticks']=to_c;r['coincident_edge_offsets_ticks']=same
    for off in range(MAX_STEPS+1):
        step=None
        if off:step=one_tick(console,now,timeout);now=step['after_game_time']
        s=observe(console,'MCHEADLESS_CHAIN_STEP_'+str(off),now,timeout,N);s['offset_ticks']=off
        if step:s['step']=step
        samples.append(s)
        if off==0:need((s['a_count'],s['b_count'],s['chest_count'])==(N,0,0),'chain insertion not observed at offset zero')
        a_out=last_a-s['a_count'];c_in=s['chest_count']-last_c;need(a_out in(0,1)and c_in in(0,1)and s['b_count']==last_b+a_out-c_in,'chain edge count balance/monotonicity failed')
        s['observed_a_out']=a_out;s['observed_chest_in']=c_in
        if a_out:to_b.append(off)
        if c_in:to_c.append(off)
        if a_out and c_in:same.append(off)
        last_a,last_b,last_c=s['a_count'],s['b_count'],s['chest_count']
        if a_empty is None and last_a==0:a_empty=off
        if last_a==last_b==0:
            if drained is None:drained=off
        if drained is not None:
            need((last_a,last_b,last_c)==(0,0,N),'chain inventory unstable after drain')
            if off>=drained+2:break
    r['first_a_empty_offset_ticks']=a_empty;r['first_drained_offset_ticks']=drained
    need(a_empty is not None and drained is not None and len(to_b)==len(to_c)==N and samples[-1]['offset_ticks']>=drained+2,'chain did not fully transfer in bounded timeline')
    console.send('tick unfreeze');r['unfreeze_response']=console.wait(UNFREEZE,timeout,'chain_unfreeze')['message'];r['post_unfreeze_settle']=sprint(console,20,timeout);r['final_freeze']=freeze(console,timeout);final=observe(console,'MCHEADLESS_CHAIN_FINAL',r['final_freeze']['stable_game_time'],timeout,N);settled(final);r['final']=final

# Separate strict closed-entity reader; inherits only the plain one-stack
# Items parser from the isolated one-hopper fixture, not its topology.
def read_entities(data,cx,cz):
    r=Reader(data);require(r.u8()==10,'invalid_nbt_root');r.string();coords_seen={};version=None;status=None;seen_be=False;found={}
    for typ,k in r.compound(1):
        if k in (b'xPos',b'zPos'):require(typ==3 and k not in coords_seen,'bad_chain_entity_chunk_coordinate');coords_seen[k]=r.i32()
        elif k==b'DataVersion':require(typ==3 and version is None,'bad_chain_entity_data_version');version=r.i32()
        elif k==b'Status':require(typ==8 and status is None,'bad_chain_entity_chunk_status');status=ascii_string(r)
        elif k==b'block_entities':
            require(typ==9 and not seen_be,'bad_chain_block_entities_tag');seen_be=True;kind=r.u8();n=r.length();require((kind==0 and n==0)or kind==10,'bad_chain_block_entities_list');require(n<=4096,'chain_block_entities_count_limit')
            for _ in range(n):
                values={};seen=set();payloads={}
                for t,key in r.compound(3):
                    require(key not in seen,'duplicate_chain_block_entity_field');seen.add(key)
                    if key in (b'x',b'y',b'z'):require(t==3,'bad_chain_entity_pos');values[key]=r.i32()
                    elif key==b'id':require(t==8,'bad_chain_entity_id');values[key]=ascii_string(r)
                    else:
                        a=r.pos;r.skip(t,4)
                        if key in (b'Items',b'TransferCooldown'):payloads[key]=(t,a,r.pos)
                require(all(k in values for k in (b'x',b'y',b'z',b'id')),'missing_chain_entity_identity');p=tuple(values[k]for k in (b'x',b'y',b'z'));ident=values[b'id'];require(id_ok(ident)and p[0]//16==cx and p[2]//16==cz,'invalid_chain_entity_identity')
                if not all(lo<=v<=hi for lo,v,hi in zip(MIN,p,MAX)):continue
                require(p in (A,B,C)and p not in found and ident==(CHEST_ID if p==C else HOPPER_ID)and b'LootTable'not in seen and b'LootTableSeed'not in seen,'unexpected_chain_entity');require(b'Items'in payloads,'missing_explicit_chain_items');t,a,b=payloads[b'Items'];items=read_saved_items(r.data[a:b],t);cd=None
                if p!=C:
                    require(b'TransferCooldown'in payloads,'missing_chain_cooldown');t,a,b=payloads[b'TransferCooldown'];require(t==3 and b-a==4,'wrong_chain_saved_cooldown_type');cd=Reader(r.data[a:b]).i32();require(-1<=cd<=80,'bad_chain_cooldown')
                else:require(b'TransferCooldown'not in payloads,'unexpected_chain_chest_cooldown')
                found[p]={'id':ident,'position':list(p),'items':items,'transfer_cooldown':cd}
        else:r.skip(typ,2)
    require(r.pos==len(r.data)and coords_seen=={b'xPos':cx,b'zPos':cz}and version==4440 and status=='minecraft:full'and seen_be,'invalid_pinned_full_chain_entity_chunk');return found

def audit_saved(work,phase,final,temporal_samples):
    region=Path(work)/'smoke-world'/'region';expected={p:(STONE,{})for p in FLOORS};expected.update({A:(HOPPER_ID,HOPPER_PROPS),B:(HOPPER_ID,HOPPER_PROPS),C:(CHEST_ID,CHEST_PROPS)});cells=nonair=0;be={}
    for cz in range(-1,2):
        for cx in range(-1,2):
            raw=read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz);parts=parse_chunk(raw,cx,cz);got=read_entities(raw,cx,cz);need(not(set(got)&set(be)),'duplicate closed chain entities');be.update(got)
            for sy in range(11,14):
                b=parts.get(sy);need(b is not None,'missing saved chain margin section')
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16);v=b.entries[b.index_at(i)];want=expected.get(p,(AIR,{}));need((v['id'],v['properties'])==want,'saved chain block mismatch '+str(p));cells+=1;nonair+=want[0]!=AIR
    need(cells==110592 and nonair==6 and set(be)=={A,B,C},'incomplete saved chain margin');
    for p,k in ((A,'a'),(B,'b'),(C,'chest')):
        need(be[p]['items']==final[k+'_items'],'closed chain inventory differs from frozen final')
    sec=export_section(region,ORIGIN)
    for i,j in enumerate(sec['states']):
        p=(i%16,192+i//256,(i//16)%16);v=sec['palette'][j];need((v['id'],v['properties'])==expected.get(p,(AIR,{})),'closed chain target mismatch')
    sec['block_entities']=[be[A],be[B],be[C]];path=Path(work)/f'hopper-chain-private-{phase}-x0-y192-z0.json';raw=json.dumps(sec,ensure_ascii=True,separators=(',',':')).encode();need(len(raw)<=512*1024,'chain snapshot exceeds cap');fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,'wb')as f:f.write(raw)
    saved_pair=[be[A]['transfer_cooldown'],be[B]['transfer_cooldown']];live_pair=[final['a_cooldown'],final['b_cooldown']]
    matches=[s['offset_ticks']for s in temporal_samples if s['a_items']==be[A]['items']and s['b_items']==be[B]['items']and s['chest_items']==be[C]['items']and [s['a_cooldown'],s['b_cooldown']]==saved_pair]
    return {'phase':phase,'target_cells_verified':4096,'margin_block_cells_verified':cells,'non_air':nonair,'block_entities_verified':3,'a_count':0,'b_count':0,'chest_count':N,
        'a_cooldown':saved_pair[0],'b_cooldown':saved_pair[1],'live_frozen_cooldowns':live_pair,'saved_cooldowns_equal_live':saved_pair==live_pair,'matching_temporal_sample_offsets_ticks':matches,'snapshot_file':path.name,'sha256':hashlib.sha256(raw).hexdigest()}

def run(args,result,*,test_pin=None):
    work,argv=prepare(args,result,test_pin)
    result.update(fixture='hopper-chain-temporal',result_scope='temporal_and_inventories_exact_saved_cooldowns_observed_separately',official_tick_docs=DOC_URL,geometry={'origin':list(ORIGIN),'margin_origin':list(MIN),'margin_dimensions':[48]*3,'floors':[list(p)for p in FLOORS],'hopper_a':list(A),'hopper_b':list(B),'hopper_properties':HOPPER_PROPS,'chest':list(C),'chest_properties':CHEST_PROPS,'insert_item':ITEM,'insert_count':N},runs=[])
    for phase in ('temporal','restart'):
        r={'phase':phase};result['runs'].append(r);console=Console(argv,work,phase)
        try:
            r.update(console.ready(args.ready_timeout));r['ready']=True
            if phase=='temporal':r['timeline']={};timeline(console,args.command_timeout,r['timeline']);final=r['timeline']['final']
            else:
                console.send('forceload add -16 -16 31 31');r['settle']=sprint(console,20,args.command_timeout);r['freeze']=freeze(console,args.command_timeout);final=observe(console,'MCHEADLESS_CHAIN_RESTART',r['freeze']['stable_game_time'],args.command_timeout,N);settled(final);r['restart']=final
            console.send('save-all flush');console.wait(INFO+r'Saved the game\s*$',args.command_timeout,'chain_save');r['save_flush']=True;r['exit_code']=console.stop(args.command_timeout)
        finally:console.cleanup()
        if test_pin is None:r['saved_state']=audit_saved(work,phase,final,result['runs'][0]['timeline']['samples'])
        else:r['saved_state_skipped']='synthetic protocol fixture has no Anvil data'
    if test_pin is None:result['saved_cooldown_persistence_exact']=all(r['saved_state']['saved_cooldowns_equal_live']for r in result['runs'])
    if sys.platform=='linux':result['peak_child_rss_kib']=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    result['status']='pass'

def main(argv=None,*,test_pin=None):
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--jar',type=Path,required=True);p.add_argument('--work-dir',type=Path,required=True);p.add_argument('--expected-sha1',default=OFFICIAL_SHA1);p.add_argument('--java',default='java');p.add_argument('--accept-eula',action='store_true');p.add_argument('--ready-timeout',type=bounded_int(1,600),default=180);p.add_argument('--command-timeout',type=bounded_int(1,180),default=60);p.add_argument('--heap-mib',type=bounded_int(512,4096),default=1024);a=p.parse_args(argv);r={'schema_version':1,'status':'failed','scope':'dedicated_server_no_players_no_rendering'}
    try:run(a,r,test_pin=test_pin)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError)as e:r['error']=str(e)[:1000]
    except KeyboardInterrupt:r['error']='interrupted'
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r['status']=='pass'else 1
if __name__=='__main__':raise SystemExit(main())
