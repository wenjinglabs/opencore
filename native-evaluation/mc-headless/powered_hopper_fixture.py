#!/usr/bin/env python3
"""Pinned vanilla powered-hopper lock, cooldown expiry and resume reference.
One hopper->chest, 4 plain stones, direct adjacent redstone source toggled
while frozen. Exact per-tick observations; separately audited stored CD.
"""
import argparse,hashlib,json,os,resource,subprocess,sys
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from anvil_probe import ProbeError,read_region,parse_chunk,export_section
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import need,freeze,stable_time,one_tick,query_time,UNFREEZE,DOC_URL
from hopper_timing_fixture import (ORIGIN,CLEAR_MIN,CLEAR_MAX,HOPPER,CHEST,FLOORS,HOPPER_ID,CHEST_ID,HOPPER_PROPS,CHEST_PROPS,CHEST_STATE,ITEM,N,AIR,STONE,contents,setup,set_block,read_block_entities)

SOURCE=(7,201,8);POWER='minecraft:redstone_block';HOLD_AFTER_EXPIRY=2;MAX_INITIAL=16;MAX_POWERED=80;MAX_RESUME=80

def controls(console,token,powered,timeout):
    hs=HOPPER_ID+'[enabled='+str(not powered).lower()+',facing=east]'
    console.send(state_predicate([(FLOORS[0],STONE),(FLOORS[1],STONE),(HOPPER,hs),(CHEST,CHEST_STATE),(SOURCE,POWER if powered else AIR),((8,202,8),AIR),((9,202,8),AIR)],token+'_CONTROLS'))
    console.wait(marker(token+'_CONTROLS'),timeout,'powered_hopper_controls')

def observe(console,token,tick,powered,timeout,total):
    before=query_time(console,timeout);need(before==tick,'powered hopper sample not at intended frozen tick');controls(console,token,powered,timeout);a=contents(console,timeout);b=contents(console,timeout);after=query_time(console,timeout)
    need(a==b and before==after==tick,'powered hopper contents/cooldown or time changed during sample');need(a['hopper_count']+a['chest_count']==total,'powered hopper item conservation failed')
    return {'token':token,'game_time':tick,'game_time_before':before,'game_time_after':after,'controls_verified':True,'contents_rechecked':True,'source_present':powered,'hopper_enabled':not powered,**a}

def insert(console,tick,timeout):
    need(stable_time(console,timeout,tick)==tick,'insertion not frozen');cmd='item replace block 8 201 8 container.0 with minecraft:stone 4';console.send(cmd);console.send('say MCHEADLESS_POWERED_HOPPER_INSERT_BARRIER');console.wait(marker('MCHEADLESS_POWERED_HOPPER_INSERT_BARRIER'),timeout,'powered_hopper_insert_barrier');after=query_time(console,timeout);need(after==tick,'hopper insertion advanced time')
    return {'request':cmd,'ordered_barrier_verified':True,'game_time_before':tick,'game_time_after':after}

def change_power(console,on,tick,timeout):
    need(stable_time(console,timeout,tick)==tick,'power mutation not at stable frozen tick');set_block(console,SOURCE,POWER if on else AIR,timeout);after=query_time(console,timeout);need(after==tick,'power mutation advanced time')
    return {'source_present':on,'game_time_before':tick,'game_time_after':after,'response':'Changed the block at 7, 201, 8'}

def sample_offset(console,prefix,phase_off,now,base,powered,timeout,step=None):
    s=observe(console,'MCHEADLESS_POWERED_HOPPER_'+prefix+'_'+str(phase_off),now,powered,timeout,N);s.update(phase_offset_ticks=phase_off,offset_ticks=now-base)
    if step:s['step']=step
    return s

def settle_check(s):need(s['hopper_count']==0 and s['chest_count']==N and s['source_present']is False and s['hopper_enabled']is True and s['transfer_cooldown']<=0,'final powered hopper did not settle')

def timeline(console,timeout,r):
    r['setup']=setup(console,timeout);r['freeze']=freeze(console,timeout);base=r['freeze']['stable_game_time'];r['initial']=observe(console,'MCHEADLESS_POWERED_HOPPER_INITIAL',base,False,timeout,0);r['insertion']=insert(console,base,timeout)
    initial=[];r['before_power_samples']=initial;now=base;first=None
    for off in range(MAX_INITIAL+1):
        step=None
        if off:step=one_tick(console,now,timeout);now=step['after_game_time']
        s=sample_offset(console,'BEFORE',off,now,base,False,timeout,step);initial.append(s)
        need(s['chest_count']in(0,1),'more than first stone transferred before power')
        if off==0:need(s['hopper_count']==N and s['chest_count']==0,'actual frozen insertion not observed')
        if s['chest_count']==1:first=off;break
    need(first is not None,'no bounded initial transfer');r['initial_transfer_offset_ticks']=first
    r['power_on']=change_power(console,True,now,timeout);powered=[];r['powered_samples']=powered;expiry=None
    for off in range(MAX_POWERED+1):
        step=None
        if off:step=one_tick(console,now,timeout);now=step['after_game_time']
        s=sample_offset(console,'LOCKED',off,now,base,True,timeout,step);powered.append(s)
        need(s['hopper_count']==N-1 and s['chest_count']==1,'unexpected item movement while powered/disabled')
        if s['transfer_cooldown']<=0:
            if expiry is None:expiry=off
        if expiry is not None:
            need(s['transfer_cooldown']<=0,'powered cooldown restarted after expiry')
            if off>=expiry+HOLD_AFTER_EXPIRY:break
    need(expiry is not None and powered[-1]['phase_offset_ticks']>=expiry+HOLD_AFTER_EXPIRY,'no bounded locked cooldown expiry and hold');r['first_powered_cooldown_nonpositive_phase_offset_ticks']=expiry;r['powered_hold_after_expiry_ticks']=HOLD_AFTER_EXPIRY
    r['power_off']=change_power(console,False,now,timeout);resume=[];r['resume_samples']=resume;prev=1;resumed=[];r['resume_transfer_phase_offsets_ticks']=resumed;drain=None
    for off in range(MAX_RESUME+1):
        step=None
        if off:step=one_tick(console,now,timeout);now=step['after_game_time']
        s=sample_offset(console,'RESUME',off,now,base,False,timeout,step);resume.append(s);diff=s['chest_count']-prev;need(diff in(0,1),'unexpected resumed transfer delta');prev=s['chest_count']
        if diff:resumed.append(off)
        if s['hopper_count']==0:
            if drain is None:drain=off
        if drain is not None:
            need(s['hopper_count']==0 and s['chest_count']==N,'resumed drain not stable')
            if off>=drain+2:break
    need(len(resumed)==N-1 and drain is not None and resume[-1]['phase_offset_ticks']>=drain+2,'no complete bounded resumed transfer');r['first_resume_transfer_phase_offset_ticks']=resumed[0];r['first_drained_phase_offset_ticks']=drain;r['first_drained_offset_ticks']=resume[drain]['offset_ticks']
    console.send('tick unfreeze');r['unfreeze_response']=console.wait(UNFREEZE,timeout,'powered_hopper_unfreeze')['message'];r['post_unfreeze_settle']=sprint(console,20,timeout);r['final_freeze']=freeze(console,timeout);s=observe(console,'MCHEADLESS_POWERED_HOPPER_FINAL',r['final_freeze']['stable_game_time'],False,timeout,N);settle_check(s);r['final']=s

def audit_saved(work,phase,final,temporal):
    region=Path(work)/'smoke-world'/'region';expected={FLOORS[0]:(STONE,{}),FLOORS[1]:(STONE,{}),HOPPER:(HOPPER_ID,HOPPER_PROPS),CHEST:(CHEST_ID,CHEST_PROPS)};cells=nonair=0;be={}
    for cz in range(-1,2):
        for cx in range(-1,2):
            raw=read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz);parts=parse_chunk(raw,cx,cz);got=read_block_entities(raw,cx,cz);need(not(set(got)&set(be)),'duplicate powered hopper block entity');be.update(got)
            for sy in range(11,14):
                b=parts.get(sy);need(b is not None,'missing powered hopper margin section')
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16);v=b.entries[b.index_at(i)];want=expected.get(p,(AIR,{}));need((v['id'],v['properties'])==want,'closed powered hopper block mismatch '+str(p));cells+=1;nonair+=want[0]!=AIR
    need(cells==110592 and nonair==4 and set(be)=={HOPPER,CHEST},'incomplete powered hopper margin audit');need(be[HOPPER]['items']==final['hopper_items']and be[CHEST]['items']==final['chest_items'],'closed powered hopper inventory mismatch')
    sec=export_section(region,ORIGIN)
    for i,j in enumerate(sec['states']):
        p=(i%16,192+i//256,(i//16)%16);v=sec['palette'][j];need((v['id'],v['properties'])==expected.get(p,(AIR,{})),'closed powered hopper target differs')
    sec['block_entities']=[be[HOPPER],be[CHEST]];path=Path(work)/f'powered-hopper-private-{phase}-x0-y192-z0.json';raw=json.dumps(sec,ensure_ascii=True,separators=(',',':')).encode();need(len(raw)<=512*1024,'powered hopper snapshot exceeds cap');fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,'wb')as f:f.write(raw)
    saved=be[HOPPER]['transfer_cooldown'];live=final['transfer_cooldown'];samples=temporal['before_power_samples']+temporal['powered_samples']+temporal['resume_samples']+[temporal['final']]
    matches=[s['token']for s in samples if s['hopper_items']==be[HOPPER]['items']and s['chest_items']==be[CHEST]['items']and s['transfer_cooldown']==saved]
    return {'phase':phase,'target_cells_verified':4096,'margin_block_cells_verified':cells,'non_air':nonair,'block_entities_verified':2,'hopper_count':0,'chest_count':N,'transfer_cooldown':saved,'live_frozen_cooldown':live,'saved_cooldown_equal_live':saved==live,'matching_temporal_sample_tokens':matches,'snapshot_file':path.name,'sha256':hashlib.sha256(raw).hexdigest()}

def run(args,result,*,test_pin=None):
    work,argv=prepare(args,result,test_pin);result.update(fixture='powered-hopper-temporal',result_scope='live_temporal_and_inventories_exact_saved_cooldown_observed_separately',official_tick_docs=DOC_URL,geometry={'origin':list(ORIGIN),'margin_origin':list(CLEAR_MIN),'margin_dimensions':[48]*3,'floors':[list(p)for p in FLOORS],'hopper':list(HOPPER),'hopper_facing':'east','chest':list(CHEST),'chest_properties':CHEST_PROPS,'power_source':list(SOURCE),'source_block':POWER,'insert_item':ITEM,'insert_count':N},runs=[])
    for phase in ('temporal','restart'):
        r={'phase':phase};result['runs'].append(r);console=Console(argv,work,phase)
        try:
            r.update(console.ready(args.ready_timeout));r['ready']=True
            if phase=='temporal':r['timeline']={};timeline(console,args.command_timeout,r['timeline']);final=r['timeline']['final']
            else:
                console.send('forceload add -16 -16 31 31');r['settle']=sprint(console,20,args.command_timeout);r['freeze']=freeze(console,args.command_timeout);final=observe(console,'MCHEADLESS_POWERED_HOPPER_RESTART',r['freeze']['stable_game_time'],False,args.command_timeout,N);settle_check(final);r['restart']=final
            console.send('save-all flush');console.wait(INFO+r'Saved the game\s*$',args.command_timeout,'powered_hopper_save');r['save_flush']=True;r['exit_code']=console.stop(args.command_timeout)
        finally:console.cleanup()
        if test_pin is None:r['saved_state']=audit_saved(work,phase,final,result['runs'][0]['timeline'])
        else:r['saved_state_skipped']='synthetic protocol fixture has no Anvil data'
    if test_pin is None:result['saved_cooldown_persistence_exact']=all(r['saved_state']['saved_cooldown_equal_live']for r in result['runs'])
    if sys.platform=='linux':result['peak_child_rss_kib']=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    result['status']='pass'

def main(argv=None,*,test_pin=None):
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--jar',type=Path,required=True);p.add_argument('--work-dir',type=Path,required=True);p.add_argument('--expected-sha1',default=OFFICIAL_SHA1);p.add_argument('--java',default='java');p.add_argument('--accept-eula',action='store_true');p.add_argument('--ready-timeout',type=bounded_int(1,600),default=180);p.add_argument('--command-timeout',type=bounded_int(1,180),default=60);p.add_argument('--heap-mib',type=bounded_int(512,4096),default=1024);a=p.parse_args(argv);r={'schema_version':1,'status':'failed','scope':'dedicated_server_no_players_no_rendering'}
    try:run(a,r,test_pin=test_pin)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError)as e:r['error']=str(e)[:1000]
    except KeyboardInterrupt:r['error']='interrupted'
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r['status']=='pass'else 1
if __name__=='__main__':raise SystemExit(main())
