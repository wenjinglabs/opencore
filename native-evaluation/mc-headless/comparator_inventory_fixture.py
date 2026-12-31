#!/usr/bin/env python3
"""Pinned vanilla chest fullness comparator signal: observed, not predicted.
Exact plain stone slot inventory, typed comparator BE signal, dust/lamp
states after settled samples, and closed final/restart NBT parity.
"""
import argparse,hashlib,json,os,re,resource,struct,subprocess,sys,time
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from anvil_probe import ProbeError,Reader,require,read_region,parse_chunk,export_section,id_ok
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import need,freeze,stable_time,query_time,UNFREEZE,DOC_URL
from furnace_timing_fixture import top_fields
from hopper_timing_fixture import FILL_ACK,ascii_string

ORIGIN=(0,192,0);MIN=(-16,176,-16);MAX=(31,223,31);CHEST=(8,201,8);COMP=(9,201,8);DUST=(10,201,8);LAMP=(11,201,8);FLOORS=tuple((x,200,8)for x in range(8,12))
AIR='minecraft:air';STONE='minecraft:stone';CHEST_ID='minecraft:chest';COMP_ID='minecraft:comparator';DUST_ID='minecraft:redstone_wire';LAMP_ID='minecraft:redstone_lamp';CHEST_PROPS={'facing':'north','type':'single','waterlogged':'false'}
TARGET_TOTALS=(0,1,64,123,124,864,1727,1728,0,124);SETTLE=40


def expected_items(total):
    need(type(total)is int and 0<=total<=1728,'invalid chest total');return [{'slot':i,'count':min(64,total-i*64),'id':STONE}for i in range((total+63)//64)]

def parse_items(text):
    need(type(text)is str and len(text)<=4096,'chest Items SNBT bound');text=text.strip()
    if text=='[]':return []
    m=re.fullmatch(r'\[\s*(\{[^{}\[\]]+\}(?:\s*,\s*\{[^{}\[\]]+\}){0,26})\s*\]',text);need(m is not None,'unexpected chest Items shape');out={}
    for stack in re.findall(r'\{([^{}]+)\}',m[1]):
        v={}
        for field in stack.split(','):
            f=field.strip();s=re.fullmatch(r'Slot\s*:\s*(0|[1-9][0-9]?)b',f);c=re.fullmatch(r'count\s*:\s*([1-9][0-9]?)',f);i=re.fullmatch(r'id\s*:\s*"minecraft:stone"',f)
            if s:k,x='slot',int(s[1])
            elif c:k,x='count',int(c[1])
            elif i:k,x='id',STONE
            else:raise Failure('unexpected typed chest stone stack field')
            need(k not in v,'duplicate chest stack field');v[k]=x
        need(set(v)=={'slot','count','id'}and 0<=v['slot']<27 and 1<=v['count']<=64 and v['slot']not in out,'bad chest stone slot/count');out[v['slot']]=v
    return [out[k]for k in sorted(out)]

def signal_value(text):
    need(type(text)is str and (m:=re.fullmatch(r'(0|[1-9][0-9]?)([bs]?)',text))is not None,'bad typed comparator output');v=int(m[1]);need(0<=v<=15,'comparator signal outside 0..15');return v,{'':'int','b':'byte','s':'short'}[m[2]]

def data(console,p,field,timeout):
    need(p in(CHEST,COMP)and field in(None,'Items','OutputSignal','output_signal'),'bad fixed comparator data query');console.send('data get block '+' '.join(map(str,p))+(' '+field if field else ''));pat=re.compile(INFO+r'(?:The block at )?'+', '.join(map(str,p))+r' has the following block data: (.{1,4600}?)\s*$');return console.wait(pat,timeout,'comparator_data_'+str(field))[1]

def discover(console,timeout):
    fields=top_fields(data(console,COMP,None,timeout));need(fields.get('id')=='"minecraft:comparator"'and all(fields.get(k)==str(v)for k,v in zip('xyz',COMP)),'unexpected comparator full block data identity');names=[k for k in ('OutputSignal','output_signal')if k in fields];need(len(names)==1,'ambiguous/missing actual comparator output field');v,t=signal_value(fields[names[0]]);return {'name':names[0],'tag':t,'initial':v}

def contents(console,schema,timeout):
    items=parse_items(data(console,CHEST,'Items',timeout));v,t=signal_value(data(console,COMP,schema['name'],timeout));need(t==schema['tag'],'comparator output type changed');return {'items':items,'stone_count':sum(s['count']for s in items),'comparator_output':v}

def chest_state():return CHEST_ID+'[facing=north,type=single,waterlogged=false]'
def comp_state(on):return COMP_ID+'[facing=west,mode=compare,powered='+str(on).lower()+']'
def dust_state(n):return DUST_ID+'[east=side,north=none,power='+str(n)+',south=none,west=side]'
def lamp_state(on):return LAMP_ID+'[lit='+str(on).lower()+']'

def choice(console,p,token,possible,timeout):
    names={k:v for k,_,v in possible}
    for k,b,_ in possible:console.send(state_predicate([(p,b)],token+'_'+k))
    console.send('say '+token+'_END');pat=re.compile(INFO+r'(?:\[Not Secure\]\s+)?\[Server\]\s+'+re.escape(token)+r'_('+'|'.join(names)+r'|END)\s*$');seen=[];deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        x=console.wait(pat,max(.05,deadline-time.monotonic()),'comparator_exact_choice')[1]
        if x=='END':break
        seen.append(x);need(len(seen)<=1,'ambiguous comparator/dust/lamp predicate')
    else:raise Failure('comparator predicate barrier absent')
    need(len(seen)==1,'unknown or absent comparator/dust/lamp state');return names[seen[0]]

def observe(console,token,tick,total,schema,timeout):
    before=query_time(console,timeout);need(before==tick,'comparator sample not at intended frozen time');controls=[(p,STONE)for p in FLOORS]+[(CHEST,chest_state())]+[((x,201,z),AIR)for x in(9,10)for z in(7,9)];console.send(state_predicate(controls,token+'_CONTROLS'));console.wait(marker(token+'_CONTROLS'),timeout,'comparator_controls')
    c=choice(console,COMP,token+'_COMP',[('on',comp_state(True),True),('off',comp_state(False),False)],timeout);d=choice(console,DUST,token+'_DUST',[('p'+str(n),dust_state(n),n)for n in range(16)],timeout);l=choice(console,LAMP,token+'_LAMP',[('on',lamp_state(True),True),('off',lamp_state(False),False)],timeout)
    a=contents(console,schema,timeout);b=contents(console,schema,timeout);after=query_time(console,timeout);need(a==b and before==after==tick,'comparator contents or game time changed during sample');need(a['items']==expected_items(total)and a['stone_count']==total,'comparator inventory differs from authored slot contents')
    # No fullness-to-output formula asserted. Check independent actual
    # comparator output BE, wire and powered/lamp consistency for this setup.
    need(a['comparator_output']==d and c is (d>0) and l is (d>0),'observed comparator BE/dust/powered/lamp disagree')
    return {'token':token,'game_time':tick,'game_time_before':before,'game_time_after':after,'controls_verified':True,'contents_rechecked':True,'target_stone_count':total,'comparator_powered':c,'dust_power':d,'lamp_lit':l,**a}

def set_block(console,p,b,timeout):
    console.send('setblock '+' '.join(map(str,p))+' '+b);console.wait(INFO+r'Changed the block at '+', '.join(map(str,p))+r'\.?\s*$',timeout,'comparator_setblock_ack')

def setup(console,timeout):
    console.send('forceload add -16 -16 31 31');console.wait(INFO+r'Marked 9 chunks in minecraft:overworld from \[-1, -1\] to \[1, 1\] to be force loaded\s*$',timeout,'comparator_force_load');pre=sprint(console,40,timeout);clears=[]
    for y in range(176,224,8):console.send(f'fill -16 {y} -16 31 {y+7} 31 minecraft:air');m=console.wait(FILL_ACK,timeout,'comparator_clear_slab');n=0 if m[1]is None else int(m[1]);need(0<=n<=18432,'unexpected clear count');clears.append(n)
    for p in FLOORS:set_block(console,p,STONE,timeout)
    for p,b in ((LAMP,lamp_state(False)),(CHEST,chest_state()),(COMP,comp_state(False)),(DUST,dust_state(0))):set_block(console,p,b,timeout)
    return {'preload':pre,'settle':sprint(console,SETTLE,timeout),'clear_changed_blocks_per_slab':clears}

def edit_inventory(console,previous,total,tick,schema,index,timeout):
    need(stable_time(console,timeout,tick)==tick,'inventory edit not frozen');prev={s['slot']:s['count']for s in expected_items(previous)};new={s['slot']:s['count']for s in expected_items(total)};commands=[]
    for i in range(27):
        old=prev.get(i,0);n=new.get(i,0)
        if old!=n:
            cmd=f'item replace block 8 201 8 container.{i} with '+(STONE+' '+str(n)if n else AIR);commands.append(cmd);console.send(cmd)
    token='MCHEADLESS_COMPARATOR_EDIT_'+str(index)+'_BARRIER';console.send('say '+token);console.wait(marker(token),timeout,'comparator_inventory_edit_barrier');after=query_time(console,timeout);need(after==tick,'inventory edit advanced time')
    items=parse_items(data(console,CHEST,'Items',timeout));need(items==expected_items(total),'exact chest edit not established');need(query_time(console,timeout)==tick,'inventory verification advanced time')
    return {'previous_total':previous,'target_total':total,'commands':commands,'ordered_barrier_verified':True,'frozen_inventory_verified':True,'game_time_before':tick,'game_time_after':after}

def timeline(console,timeout,r):
    r['setup']=setup(console,timeout);r['initial_freeze']=freeze(console,timeout);tick=r['initial_freeze']['stable_game_time'];schema=discover(console,timeout);r['counter_schema']=schema;r['samples']=[];r['edits']=[]
    for index,total in enumerate(TARGET_TOTALS):
        if index:
            ed=edit_inventory(console,TARGET_TOTALS[index-1],total,tick,schema,index,timeout);r['edits'].append(ed);console.send('tick unfreeze');ed['unfreeze_response']=console.wait(UNFREEZE,timeout,'comparator_unfreeze')['message'];ed['settle']=sprint(console,SETTLE,timeout);ed['freeze']=freeze(console,timeout);tick=ed['freeze']['stable_game_time']
        s=observe(console,'MCHEADLESS_COMPARATOR_STAGE_'+str(index),tick,total,schema,timeout);s['stage_index']=index;r['samples'].append(s)
        if index==0:need(s['comparator_output']==schema['initial'],'initial discovered output differs')
    signals=[s['comparator_output']for s in r['samples']];need(all(sig==0 for n,sig in zip(TARGET_TOTALS,signals)if n==0)and any(sig>0 for n,sig in zip(TARGET_TOTALS,signals)if n>0),'inert comparator: no observed positive inventory-linked signal');need(signals[4]==signals[-1],'repeated equal inventory output differs')
    return schema

# Strict closed target block entities; actual comparator tag discovered from
# initial live schema. No raw unrelated fields retained/exported.
def read_saved_items(raw,t):
    require(t==9,'bad chest saved Items tag');r=Reader(raw);typ=r.u8();n=r.length();require((typ==0 and n==0)or typ==10,'bad chest saved list type');require(n<=27,'too many chest stacks');out={}
    for _ in range(n):
        vals={}
        for typ,k in r.compound(2):
            require(k not in vals,'duplicate saved chest stack key')
            if k==b'Slot':require(typ==1,'bad saved slot tag');v=r.i8()
            elif k==b'count':require(typ==3,'bad saved count tag');v=r.i32()
            elif k==b'id':require(typ==8,'bad saved item id tag');v=ascii_string(r)
            else:raise ProbeError('unexpected saved chest item field')
            vals[k]=v
        require(set(vals)=={b'Slot',b'count',b'id'}and 0<=vals[b'Slot']<27 and vals[b'Slot']not in out and 1<=vals[b'count']<=64 and vals[b'id']==STONE,'bad saved chest stone stack');i=vals[b'Slot'];out[i]={'slot':i,'count':vals[b'count'],'id':STONE}
    require(r.pos==len(r.data),'trailing saved Items');return [out[k]for k in sorted(out)]

def saved_signal(raw,typ,tag):
    fmt,t,n={'byte':('>b',1,1),'short':('>h',2,2),'int':('>i',3,4)}[tag];require(typ==t and len(raw)==n,'wrong saved comparator signal tag');v=struct.unpack(fmt,raw)[0];require(0<=v<=15,'bad saved signal');return v

def read_entities(data,cx,cz,schema):
    r=Reader(data);require(r.u8()==10,'bad_nbt_root');r.string();coords={};version=None;status=None;seen_be=False;found={};signal_key=schema['name'].encode()
    for typ,k in r.compound(1):
        if k in (b'xPos',b'zPos'):require(typ==3 and k not in coords,'bad_entity_chunk_coord');coords[k]=r.i32()
        elif k==b'DataVersion':require(typ==3 and version is None,'bad_entity_data_version');version=r.i32()
        elif k==b'Status':require(typ==8 and status is None,'bad_entity_chunk_status');status=ascii_string(r)
        elif k==b'block_entities':
            require(typ==9 and not seen_be,'bad_block_entities_tag');seen_be=True;it=r.u8();n=r.length();require((it==0 and n==0)or it==10,'bad_block_entities_list');require(n<=4096,'entity_count_limit')
            for _ in range(n):
                vals={};keys=set();payload={}
                for t,key in r.compound(3):
                    require(key not in keys,'duplicate_block_entity_field');keys.add(key)
                    if key in(b'x',b'y',b'z'):require(t==3,'bad_entity_position_tag');vals[key]=r.i32()
                    elif key==b'id':require(t==8,'bad_entity_id_tag');vals[key]=ascii_string(r)
                    else:
                        a=r.pos;r.skip(t,4)
                        if key in(b'Items',signal_key):payload[key]=(t,a,r.pos)
                require(all(k in vals for k in(b'x',b'y',b'z',b'id')),'missing_entity_identity');p=tuple(vals[k]for k in(b'x',b'y',b'z'));ident=vals[b'id'];require(id_ok(ident)and p[0]//16==cx and p[2]//16==cz,'bad_entity_identity')
                if not all(lo<=v<=hi for lo,v,hi in zip(MIN,p,MAX)):continue
                require(p in(CHEST,COMP)and p not in found and ident==(CHEST_ID if p==CHEST else COMP_ID),'unexpected_margin_entity')
                if p==CHEST:
                    require(b'Items'in payload and signal_key not in payload and b'LootTable'not in keys and b'LootTableSeed'not in keys,'bad_chest_saved_fields');t,a,b=payload[b'Items'];found[p]={'id':ident,'position':list(p),'items':read_saved_items(r.data[a:b],t)}
                else:
                    require(signal_key in payload and b'Items'not in payload,'bad_comparator_saved_fields');t,a,b=payload[signal_key];found[p]={'id':ident,'position':list(p),'signal':saved_signal(r.data[a:b],t,schema['tag']),'signal_field':schema['name'],'signal_tag':schema['tag']}
        else:r.skip(typ,2)
    require(r.pos==len(r.data)and coords=={b'xPos':cx,b'zPos':cz}and version==4440 and status=='minecraft:full'and seen_be,'bad_pinned_full_entity_metadata');return found

def expected_blocks(final):
    n=final['dust_power'];out={p:(STONE,{})for p in FLOORS};out.update({CHEST:(CHEST_ID,CHEST_PROPS),COMP:(COMP_ID,{'facing':'west','mode':'compare','powered':str(final['comparator_powered']).lower()}),DUST:(DUST_ID,{'east':'side','north':'none','power':str(n),'south':'none','west':'side'}),LAMP:(LAMP_ID,{'lit':str(final['lamp_lit']).lower()})});return out

def audit_saved(work,phase,schema,final):
    region=Path(work)/'smoke-world'/'region';expected=expected_blocks(final);cells=nonair=0;be={}
    for cz in range(-1,2):
        for cx in range(-1,2):
            raw=read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz);parts=parse_chunk(raw,cx,cz);got=read_entities(raw,cx,cz,schema);need(not(set(got)&set(be)),'duplicate comparator margin entity');be.update(got)
            for sy in range(11,14):
                b=parts.get(sy);need(b is not None,'missing comparator margin section')
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16);v=b.entries[b.index_at(i)];want=expected.get(p,(AIR,{}));need((v['id'],v['properties'])==want,'saved comparator block differs '+str(p));cells+=1;nonair+=want[0]!=AIR
    need(cells==110592 and nonair==8 and set(be)=={CHEST,COMP},'incomplete comparator margin audit');need(be[CHEST]['items']==final['items']and be[COMP]['signal']==final['comparator_output'],'saved chest inventory/comparator signal differs from live final')
    sec=export_section(region,ORIGIN)
    for i,j in enumerate(sec['states']):
        p=(i%16,192+i//256,(i//16)%16);v=sec['palette'][j];need((v['id'],v['properties'])==expected.get(p,(AIR,{})),'saved comparator target differs')
    sec['block_entities']=[be[CHEST],be[COMP]];path=Path(work)/f'comparator-private-{phase}-x0-y192-z0.json';raw=json.dumps(sec,ensure_ascii=True,separators=(',',':')).encode();need(len(raw)<=512*1024,'comparator snapshot exceeds cap');fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,'wb')as f:f.write(raw)
    return {'phase':phase,'target_cells_verified':4096,'margin_block_cells_verified':cells,'non_air':nonair,'block_entities_verified':2,'stone_count':final['stone_count'],'output_signal':be[COMP]['signal'],'output_tag':be[COMP]['signal_tag'],'live_saved_exact':True,'snapshot_file':path.name,'sha256':hashlib.sha256(raw).hexdigest()}

def run(args,result,*,test_pin=None):
    work,argv=prepare(args,result,test_pin);result.update(fixture='chest-inventory-comparator',result_scope='observed_fullness_signal_no_formula_or_tick_assumption',official_tick_docs=DOC_URL,geometry={'origin':list(ORIGIN),'margin_origin':list(MIN),'margin_dimensions':[48]*3,'floors':[list(p)for p in FLOORS],'chest':list(CHEST),'comparator':list(COMP),'dust':list(DUST),'lamp':list(LAMP),'comparator_facing':'west','comparator_mode':'compare','item':STONE,'slot_count':27,'stack_limit':64,'target_totals':list(TARGET_TOTALS),'settle_ticks':SETTLE},runs=[]);schema=None
    for phase in('temporal','restart'):
        r={'phase':phase};result['runs'].append(r);console=Console(argv,work,phase)
        try:
            r.update(console.ready(args.ready_timeout));r['ready']=True
            if phase=='temporal':r['timeline']={};schema=timeline(console,args.command_timeout,r['timeline']);final=r['timeline']['samples'][-1]
            else:
                console.send('forceload add -16 -16 31 31');r['settle']=sprint(console,SETTLE,args.command_timeout);r['freeze']=freeze(console,args.command_timeout);final=observe(console,'MCHEADLESS_COMPARATOR_RESTART',r['freeze']['stable_game_time'],TARGET_TOTALS[-1],schema,args.command_timeout);r['restart']=final;need(final['comparator_output']==result['runs'][0]['timeline']['samples'][-1]['comparator_output'],'restart comparator output differs from prior live final')
            console.send('save-all flush');console.wait(INFO+r'Saved the game\s*$',args.command_timeout,'comparator_save');r['save_flush']=True;r['exit_code']=console.stop(args.command_timeout)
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
