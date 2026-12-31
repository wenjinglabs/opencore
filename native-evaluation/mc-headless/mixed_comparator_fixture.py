#!/usr/bin/env python3
"""Pinned vanilla chest comparator with mixed authored max-stack identities.
Stone64, egg16, wooden shovel1. Observe typed slot inventory + output without
formula or timing assumptions. Strict final/restart closed NBT parity.
"""
import argparse,hashlib,json,os,re,resource,subprocess,sys
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from anvil_probe import ProbeError,Reader,require,read_region,parse_chunk,export_section,id_ok
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import need,freeze,stable_time,query_time,UNFREEZE,DOC_URL
from comparator_inventory_fixture import (ORIGIN,MIN,MAX,CHEST,COMP,DUST,LAMP,FLOORS,AIR,STONE,CHEST_ID,COMP_ID,SETTLE,chest_state,comp_state,dust_state,lamp_state,choice,data,discover,signal_value,setup,expected_blocks,saved_signal,ascii_string)

EGG='minecraft:egg';SHOVEL='minecraft:wooden_shovel';LIMITS={STONE:64,EGG:16,SHOVEL:1}
def stack(slot,ident,count):return {'slot':slot,'id':ident,'count':count}
TRIPLE=[stack(0,STONE,64),stack(1,EGG,16),stack(2,SHOVEL,1)]
FULL=[stack(i,k,LIMITS[k])for i in range(27)for k in [(STONE,EGG,SHOVEL)[i%3]]];NEAR_FULL=[{**s,'count':15}if s['slot']==1 else dict(s)for s in FULL]
STAGES=[('empty',[]),('stone_two',[stack(0,STONE,2)]),('egg_two',[stack(0,EGG,2)]),('shovel_two',[stack(0,SHOVEL,1),stack(1,SHOVEL,1)]),('stone64_egg14',[stack(0,STONE,64),stack(1,EGG,14)]),('stone64_egg15',[stack(0,STONE,64),stack(1,EGG,15)]),('mixed_triple',TRIPLE),('mixed_near_full',NEAR_FULL),('mixed_full',FULL),('empty_again',[]),('mixed_triple_again',TRIPLE)]

def parse_items(text):
    need(type(text)is str and len(text)<=4096,'mixed chest Items SNBT bound');text=text.strip()
    if text=='[]':return []
    m=re.fullmatch(r'\[\s*(\{[^{}\[\]]+\}(?:\s*,\s*\{[^{}\[\]]+\}){0,26})\s*\]',text);need(m is not None,'unexpected mixed chest Items shape');out={}
    for st in re.findall(r'\{([^{}]+)\}',m[1]):
        vals={}
        for field in st.split(','):
            f=field.strip();s=re.fullmatch(r'Slot\s*:\s*(0|[1-9][0-9]?)b',f);c=re.fullmatch(r'count\s*:\s*([1-9][0-9]?)',f);i=re.fullmatch(r'id\s*:\s*"(minecraft:(?:stone|egg|wooden_shovel))"',f)
            if s:k,v='slot',int(s[1])
            elif c:k,v='count',int(c[1])
            elif i:k,v='id',i[1]
            else:raise Failure('unsupported mixed item typed stack field')
            need(k not in vals,'duplicate mixed stack field');vals[k]=v
        need(set(vals)=={'slot','count','id'}and 0<=vals['slot']<27 and vals['slot']not in out and 1<=vals['count']<=LIMITS[vals['id']],'mixed stack exceeds authored slot/identity/count limits');out[vals['slot']]=vals
    return [out[k]for k in sorted(out)]

def contents(console,schema,timeout):
    items=parse_items(data(console,CHEST,'Items',timeout));v,t=signal_value(data(console,COMP,schema['name'],timeout));need(t==schema['tag'],'mixed comparator output type changed');return {'items':items,'item_count':sum(s['count']for s in items),'stack_count':len(items),'comparator_output':v}

def observe(console,token,tick,label,expected,schema,timeout):
    before=query_time(console,timeout);need(before==tick,'mixed comparator sample not frozen');controls=[(p,STONE)for p in FLOORS]+[(CHEST,chest_state())]+[((x,201,z),AIR)for x in(9,10)for z in(7,9)];console.send(state_predicate(controls,token+'_CONTROLS'));console.wait(marker(token+'_CONTROLS'),timeout,'mixed_comparator_controls')
    c=choice(console,COMP,token+'_COMP',[('on',comp_state(True),True),('off',comp_state(False),False)],timeout);d=choice(console,DUST,token+'_DUST',[('p'+str(n),dust_state(n),n)for n in range(16)],timeout);l=choice(console,LAMP,token+'_LAMP',[('on',lamp_state(True),True),('off',lamp_state(False),False)],timeout)
    a=contents(console,schema,timeout);b=contents(console,schema,timeout);after=query_time(console,timeout);need(a==b and before==after==tick,'mixed comparator contents/clock changed');need(a['items']==expected,'actual mixed chest item identity/slot/count mismatch');need(a['comparator_output']==d and c is(d>0)and l is(d>0),'observed signal/indicator disagreement')
    return {'token':token,'label':label,'game_time':tick,'game_time_before':before,'game_time_after':after,'controls_verified':True,'contents_rechecked':True,'comparator_powered':c,'dust_power':d,'lamp_lit':l,**a}

def edit(console,old,new,tick,index,timeout):
    need(stable_time(console,timeout,tick)==tick,'mixed inventory edits not frozen');prev={s['slot']:s for s in old};dst={s['slot']:s for s in new};commands=[]
    for i in range(27):
        if prev.get(i)!=dst.get(i):
            v=dst.get(i);cmd=f'item replace block 8 201 8 container.{i} with '+(v['id']+' '+str(v['count'])if v else AIR);commands.append(cmd);console.send(cmd)
    token='MCHEADLESS_MIXED_COMPARATOR_EDIT_'+str(index)+'_BARRIER';console.send('say '+token);console.wait(marker(token),timeout,'mixed_comparator_edit_barrier');after=query_time(console,timeout);need(after==tick,'mixed inventory edit advanced time');need(parse_items(data(console,CHEST,'Items',timeout))==new,'frozen mixed slot identities/count not established');need(query_time(console,timeout)==tick,'mixed inventory check advanced time')
    return {'stage_index':index,'commands':commands,'ordered_barrier_verified':True,'frozen_inventory_verified':True,'game_time_before':tick,'game_time_after':after}

def timeline(console,timeout,r):
    r['setup']=setup(console,timeout);r['initial_freeze']=freeze(console,timeout);tick=r['initial_freeze']['stable_game_time'];schema=discover(console,timeout);r['counter_schema']=schema;r['samples']=[];r['edits']=[]
    for idx,(label,expected)in enumerate(STAGES):
        if idx:
            ed=edit(console,STAGES[idx-1][1],expected,tick,idx,timeout);r['edits'].append(ed);console.send('tick unfreeze');ed['unfreeze_response']=console.wait(UNFREEZE,timeout,'mixed_comparator_unfreeze')['message'];ed['settle']=sprint(console,SETTLE,timeout);ed['freeze']=freeze(console,timeout);tick=ed['freeze']['stable_game_time']
        s=observe(console,'MCHEADLESS_MIXED_COMPARATOR_STAGE_'+str(idx),tick,label,expected,schema,timeout);s['stage_index']=idx;r['samples'].append(s)
        if idx==0:need(s['comparator_output']==schema['initial'],'mixed initial output discovery differs')
    observed=[s['comparator_output']for s in r['samples']];need(all(sig==0 for (_,v),sig in zip(STAGES,observed)if not v)and any(sig>0 for (_,v),sig in zip(STAGES,observed)if v),'inert mixed comparator');need(observed[6]==observed[-1],'repeated mixed triple output differs')
    return schema

# Strict mixed slot identity and typed signal from closed region data.
def saved_items(raw,t):
    require(t==9,'bad mixed saved Items tag');r=Reader(raw);typ=r.u8();n=r.length();require((typ==0 and n==0)or typ==10,'bad mixed saved Items list type');require(n<=27,'too many mixed stacks');out={}
    for _ in range(n):
        fields={}
        for typ,k in r.compound(2):
            require(k not in fields,'duplicate mixed saved stack field')
            if k==b'Slot':require(typ==1,'invalid mixed saved Slot tag');v=r.i8()
            elif k==b'count':require(typ==3,'invalid mixed saved count tag');v=r.i32()
            elif k==b'id':require(typ==8,'invalid mixed saved id tag');v=ascii_string(r)
            else:raise ProbeError('unknown mixed saved stack field')
            fields[k]=v
        require(set(fields)=={b'Slot',b'count',b'id'}and 0<=fields[b'Slot']<27 and fields[b'Slot']not in out and fields[b'id']in LIMITS and 1<=fields[b'count']<=LIMITS[fields[b'id']],'bad mixed saved slot/id/count');i=fields[b'Slot'];out[i]=stack(i,fields[b'id'],fields[b'count'])
    require(r.pos==len(r.data),'trailing mixed saved Items');return [out[k]for k in sorted(out)]

def read_entities(data,cx,cz,schema):
    r=Reader(data);require(r.u8()==10,'invalid_nbt_root');r.string();coords={};version=None;status=None;seen=False;got={};sigkey=schema['name'].encode()
    for typ,k in r.compound(1):
        if k in (b'xPos',b'zPos'):require(typ==3 and k not in coords,'bad_mixed_entity_chunk_coord');coords[k]=r.i32()
        elif k==b'DataVersion':require(typ==3 and version is None,'bad_mixed_data_version');version=r.i32()
        elif k==b'Status':require(typ==8 and status is None,'bad_mixed_chunk_status');status=ascii_string(r)
        elif k==b'block_entities':
            require(typ==9 and not seen,'bad_mixed_block_entities_tag');seen=True;it=r.u8();n=r.length();require((it==0 and n==0)or it==10,'bad_mixed_block_entities_list');require(n<=4096,'mixed_block_entities_count_limit')
            for _ in range(n):
                vals={};keys=set();payload={}
                for t,key in r.compound(3):
                    require(key not in keys,'duplicate_mixed_block_entity_field');keys.add(key)
                    if key in(b'x',b'y',b'z'):require(t==3,'bad_mixed_entity_pos_tag');vals[key]=r.i32()
                    elif key==b'id':require(t==8,'bad_mixed_entity_id_tag');vals[key]=ascii_string(r)
                    else:
                        a=r.pos;r.skip(t,4)
                        if key in(b'Items',sigkey):payload[key]=(t,a,r.pos)
                require(all(k in vals for k in(b'x',b'y',b'z',b'id')),'missing_mixed_entity_identity');p=tuple(vals[k]for k in(b'x',b'y',b'z'));ident=vals[b'id'];require(id_ok(ident)and p[0]//16==cx and p[2]//16==cz,'bad_mixed_entity_identity')
                if not all(lo<=v<=hi for lo,v,hi in zip(MIN,p,MAX)):continue
                require(p in(CHEST,COMP)and p not in got and ident==(CHEST_ID if p==CHEST else COMP_ID),'unexpected_mixed_margin_entity')
                if p==CHEST:
                    require(b'Items'in payload and sigkey not in payload and b'LootTable'not in keys and b'LootTableSeed'not in keys,'bad_mixed_saved_chest_fields');t,a,b=payload[b'Items'];got[p]={'id':ident,'position':list(p),'items':saved_items(r.data[a:b],t)}
                else:
                    require(sigkey in payload and b'Items'not in payload,'bad_mixed_saved_comparator_fields');t,a,b=payload[sigkey];got[p]={'id':ident,'position':list(p),'signal':saved_signal(r.data[a:b],t,schema['tag']),'signal_field':schema['name'],'signal_tag':schema['tag']}
        else:r.skip(typ,2)
    require(r.pos==len(r.data)and coords=={b'xPos':cx,b'zPos':cz}and version==4440 and status=='minecraft:full'and seen,'bad_pinned_full_mixed_entity_metadata');return got

def audit_saved(work,phase,schema,final):
    region=Path(work)/'smoke-world'/'region';expected=expected_blocks(final);cells=nonair=0;be={}
    for cz in range(-1,2):
        for cx in range(-1,2):
            raw=read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz);parts=parse_chunk(raw,cx,cz);got=read_entities(raw,cx,cz,schema);need(not(set(got)&set(be)),'duplicate mixed margin entity');be.update(got)
            for sy in range(11,14):
                b=parts.get(sy);need(b is not None,'missing mixed comparator margin section')
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16);v=b.entries[b.index_at(i)];want=expected.get(p,(AIR,{}));need((v['id'],v['properties'])==want,'saved mixed comparator block mismatch '+str(p));cells+=1;nonair+=want[0]!=AIR
    need(cells==110592 and nonair==8 and set(be)=={CHEST,COMP},'incomplete mixed comparator margin audit');need(be[CHEST]['items']==final['items']and be[COMP]['signal']==final['comparator_output'],'saved mixed item identities/count/signal differ from frozen final')
    sec=export_section(region,ORIGIN)
    for i,j in enumerate(sec['states']):
        p=(i%16,192+i//256,(i//16)%16);v=sec['palette'][j];need((v['id'],v['properties'])==expected.get(p,(AIR,{})),'saved mixed target mismatch')
    sec['block_entities']=[be[CHEST],be[COMP]];path=Path(work)/f'mixed-comparator-private-{phase}-x0-y192-z0.json';raw=json.dumps(sec,ensure_ascii=True,separators=(',',':')).encode();need(len(raw)<=512*1024,'mixed comparator snapshot exceeds cap');fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,'wb')as f:f.write(raw)
    return {'phase':phase,'target_cells_verified':4096,'margin_block_cells_verified':cells,'non_air':nonair,'block_entities_verified':2,'item_count':final['item_count'],'stack_count':final['stack_count'],'output_signal':be[COMP]['signal'],'output_tag':be[COMP]['signal_tag'],'live_saved_exact':True,'snapshot_file':path.name,'sha256':hashlib.sha256(raw).hexdigest()}

def run(args,result,*,test_pin=None):
    work,argv=prepare(args,result,test_pin);result.update(fixture='mixed-chest-inventory-comparator',result_scope='observed_mixed_fullness_signal_no_formula_or_tick_assumption',official_tick_docs=DOC_URL,geometry={'origin':list(ORIGIN),'margin_origin':list(MIN),'margin_dimensions':[48]*3,'floors':[list(p)for p in FLOORS],'chest':list(CHEST),'comparator':list(COMP),'dust':list(DUST),'lamp':list(LAMP),'comparator_facing':'west','comparator_mode':'compare','slot_count':27,'authored_item_stack_limits':LIMITS,'stages':[{'label':k,'items':v}for k,v in STAGES],'settle_ticks':SETTLE},runs=[]);schema=None
    for phase in('temporal','restart'):
        r={'phase':phase};result['runs'].append(r);console=Console(argv,work,phase)
        try:
            r.update(console.ready(args.ready_timeout));r['ready']=True
            if phase=='temporal':r['timeline']={};schema=timeline(console,args.command_timeout,r['timeline']);final=r['timeline']['samples'][-1]
            else:
                console.send('forceload add -16 -16 31 31');r['settle']=sprint(console,SETTLE,args.command_timeout);r['freeze']=freeze(console,args.command_timeout);label,expected=STAGES[-1];final=observe(console,'MCHEADLESS_MIXED_COMPARATOR_RESTART',r['freeze']['stable_game_time'],label,expected,schema,args.command_timeout);r['restart']=final;need(final['comparator_output']==result['runs'][0]['timeline']['samples'][-1]['comparator_output'],'restart mixed comparator signal differs')
            console.send('save-all flush');console.wait(INFO+r'Saved the game\s*$',args.command_timeout,'mixed_comparator_save');r['save_flush']=True;r['exit_code']=console.stop(args.command_timeout)
        finally:console.cleanup()
        if test_pin is None:r['saved_state']=audit_saved(work,phase,schema,final)
        else:r['saved_state_skipped']='synthetic protocol fixture has no Anvil data'
    if sys.platform=='linux':result['peak_child_rss_kib']=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    result['status']='pass'

def main(argv=None,*,test_pin=None):
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--jar',type=Path,required=True);p.add_argument('--work-dir',type=Path,required=True);p.add_argument('--expected-sha1',default=OFFICIAL_SHA1);p.add_argument('--java',default='java');p.add_argument('--accept-eula',action='store_true');p.add_argument('--ready-timeout',type=bounded_int(1,600),default=180);p.add_argument('--command-timeout',type=bounded_int(1,180),default=60);p.add_argument('--heap-mib',type=bounded_int(512,4096),default=1024);a=p.parse_args(argv);r={'schema_version':1,'status':'failed','scope':'dedicated_server_no_players_no_rendering'}
    try:run(a,r,test_pin=test_pin)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError)as e:r['error']=str(e)[:1000]
    except KeyboardInterrupt:r['error']='interrupted'
    print(json.dumps(r,ensure_ascii=False,sort_keys=True,allow_nan=False));return 0 if r['status']=='pass'else 1
if __name__=='__main__':raise SystemExit(main())
