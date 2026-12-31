#!/usr/bin/env python3
"""Pinned vanilla 1.21.8 single furnace, exact sampled cooking/fuel boundaries.
No assumed burn/cook time constants; discover actual counter field names/types
from initial full block data, then bounded typed queries. Closed Anvil audit.
"""
import argparse,hashlib,json,os,re,resource,struct,subprocess,sys,time
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from anvil_probe import ProbeError,Reader,require,read_region,parse_chunk,export_section,id_ok
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import need,freeze,stable_time,query_time,UNFREEZE,DOC_URL
from falling_sand_fixture import choose

ORIGIN=(0,192,0);MIN=(-16,176,-16);MAX=(31,223,31);FURNACE=(8,201,8);FLOOR=(8,200,8)
AIR='minecraft:air';STONE='minecraft:stone';ID='minecraft:furnace';COBBLE='minecraft:cobblestone';COAL='minecraft:coal'
SLOTS={0:COBBLE,1:COAL,2:STONE};COUNTERS={'cook_spent':'cooking_time_spent','cook_total':'cooking_total_time','fuel_remaining':'lit_time_remaining','fuel_total':'lit_total_time'}
FILL_ACK=re.compile(INFO+r'(?:No blocks were filled|Successfully filled ([0-9]+) block(?:s|\(s\))?)\.?\s*$')
DATA_ACK=re.compile(INFO+r'(?:The block at )?8, 201, 8 has the following block data: (.{1,2048}?)\s*$')
COUNTER_RE=re.compile(r'(-?(?:0|[1-9][0-9]{0,5}))(s?)\Z')

def counter(text):
    need(type(text)is str and (m:=COUNTER_RE.fullmatch(text))is not None,'unexpected typed furnace counter')
    v=int(m[1]);need(0<=v<=100000,'furnace counter outside bound');return (v,'short' if m[2]=='s'else 'int')

def top_fields(text):
    """Bounded top-level SNBT fields, no general value evaluation."""
    need(type(text)is str and 2<=len(text)<=2048 and text[0]=='{' and text[-1]=='}','invalid full furnace block-data shape')
    body=text[1:-1];parts=[];start=0;stack=[];quote=False;escape=False
    for i,ch in enumerate(body):
        if quote:
            if escape:escape=False
            elif ch=='\\':escape=True
            elif ch=='"':quote=False
            continue
        if ch=='"':quote=True
        elif ch in '{[':stack.append(ch);need(len(stack)<=8,'full furnace data nesting exceeds bound')
        elif ch in '}]':need(stack and stack.pop()==('{'if ch=='}'else '['),'unbalanced full furnace data')
        elif ch==',' and not stack:parts.append(body[start:i]);start=i+1
    need(not quote and not escape and not stack,'unterminated full furnace data');parts.append(body[start:]);fields={}
    for f in parts:
        m=re.fullmatch(r'\s*([A-Za-z_][A-Za-z0-9_]*)\s*:\s*(.+?)\s*',f)
        need(m is not None and m[1]not in fields,'ambiguous initial block-data field');fields[m[1]]=m[2]
    return fields

def parse_items(text):
    need(type(text)is str and len(text)<=1024,'furnace Items exceeds bound');text=text.strip()
    if text=='[]':return []
    m=re.fullmatch(r'\[\s*(\{[^{}\[\]]+\}(?:\s*,\s*\{[^{}\[\]]+\}){0,2})\s*\]',text);need(m is not None,'unsupported furnace Items shape')
    out={}
    for st in re.findall(r'\{([^{}]+)\}',m[1]):
        vals={}
        for field in st.split(','):
            q=field.strip();slot=re.fullmatch(r'Slot\s*:\s*([012])b',q);count=re.fullmatch(r'count\s*:\s*(1)',q);ident=re.fullmatch(r'id\s*:\s*"(minecraft:(?:cobblestone|coal|stone))"',q)
            if slot:k,v='slot',int(slot[1])
            elif count:k,v='count',1
            elif ident:k,v='id',ident[1]
            else:raise Failure('unsupported furnace typed stack field')
            need(k not in vals,'duplicate furnace stack field');vals[k]=v
        need(set(vals)=={'slot','count','id'} and SLOTS[vals['slot']]==vals['id'] and vals['slot']not in out,'wrong/duplicate furnace slot item');out[vals['slot']]=vals
    return [out[k]for k in sorted(out)]

def data(console,field,timeout):
    need(field is None or field=='Items' or field in COUNTERS.values(),'unexpected furnace query')
    console.send('data get block 8 201 8'+(' '+field if field else ''))
    return console.wait(DATA_ACK,timeout,'furnace_'+(field or 'full_data'))[1]

def discover(console,timeout):
    # Exact version field names must appear in a real initial NBT response.
    fields=top_fields(data(console,None,timeout));need('Items'in fields and parse_items(fields['Items'])==[],'initial full furnace Items not empty')
    out={}
    for label,name in COUNTERS.items():
        need(name in fields,'missing actual 1.21.8 furnace counter '+name);v,t=counter(fields[name]);out[label]={'name':name,'tag':t,'initial':v}
    return out

def counts(items):
    slots={i['slot']:i['count']for i in items};return {'input_count':slots.get(0,0),'fuel_count':slots.get(1,0),'output_count':slots.get(2,0)}

def contents(console,schema,timeout):
    items=parse_items(data(console,'Items',timeout));c={}
    for label,desc in schema.items():
        v,t=counter(data(console,desc['name'],timeout));need(t==desc['tag'],'furnace counter NBT type changed');c[label]=v
    return {'items':items,**counts(items),'counters':c}

def lit_state(console,token,timeout):
    console.send(state_predicate([(FLOOR,STONE),((8,202,8),AIR)],token+'_CONTROLS'));console.wait(marker(token+'_CONTROLS'),timeout,'furnace_controls')
    names=('LIT','UNLIT');vals=[]
    for name,on in zip(names,(True,False)):
        console.send(state_predicate([(FURNACE,ID+'[facing=north,lit='+str(on).lower()+']')],token+'_'+name))
    console.send('say '+token+'_END');pat=re.compile(INFO+r'(?:\[Not Secure\]\s+)?\[Server\]\s+'+re.escape(token)+r'_(LIT|UNLIT|END)\s*$');deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        v=console.wait(pat,max(.05,deadline-time.monotonic()),'furnace_lit_state')[1]
        if v=='END':break
        vals.append(v);need(len(vals)<=1,'ambiguous lit predicates')
    else:raise Failure('missing lit predicate barrier')
    need(len(vals)==1,'missing actual furnace lit state');return vals[0]=='LIT'

def observe(console,token,tick,schema,timeout,*,inserted):
    before=query_time(console,timeout);need(before==tick,'furnace observation outside intended game time')
    lit=lit_state(console,token,timeout);a=contents(console,schema,timeout);b=contents(console,schema,timeout);after=query_time(console,timeout)
    need(a==b and before==after==tick,'furnace items/counters/game time changed during sample')
    need(a['input_count']+a['output_count']==int(inserted),'cobble/stone conservation failed')
    c=a['counters'];need(c['cook_spent']<=c['cook_total'] and c['fuel_remaining']<=c['fuel_total'],'invalid furnace counter relationship')
    return {'token':token,'game_time':tick,'game_time_before':before,'game_time_after':after,'contents_rechecked':True,'controls_verified':True,'lit':lit,**a}

def step_ticks(console,before,n,timeout):
    need(type(n)is int and 1<=n<=64,'step batch outside fixed cap');need(stable_time(console,timeout,before)==before,'furnace step not frozen')
    cmd=f'tick step {n}t';console.send(cmd);pat=re.compile(INFO+r'(?P<message>(?:Stepping(?: the game)?(?: for)?|(?:The )?game is stepping(?: for)?) '+str(n)+r' tick(?:s|\(s\))?\.?)\s*$',re.I);msg=console.wait(pat,timeout,'furnace_step_ack')['message']
    deadline=time.monotonic()+timeout;prev=before
    while time.monotonic()<deadline:
        v=query_time(console,max(.05,deadline-time.monotonic()));need(prev<=v<=before+n,'furnace step exceeded bounded target');prev=v
        if v==before+n:break
        time.sleep(.02)
    else:raise Failure('furnace step failed exact tick advancement')
    end=stable_time(console,timeout,before+n)
    return {'request':cmd,'requested_ticks':n,'response':msg,'before_game_time':before,'after_game_time':v,'stable_game_time':end}

def set_block(console,p,b,timeout):
    console.send('setblock '+' '.join(map(str,p))+' '+b);console.wait(INFO+r'Changed the block at '+', '.join(map(str,p))+r'\.?\s*$',timeout,'furnace_setblock_ack')

def setup(console,timeout):
    console.send('forceload add -16 -16 31 31');console.wait(INFO+r'Marked 9 chunks in minecraft:overworld from \[-1, -1\] to \[1, 1\] to be force loaded\s*$',timeout,'furnace_force_load');pre=sprint(console,40,timeout);clears=[]
    for y in range(176,224,8):
        console.send(f'fill -16 {y} -16 31 {y+7} 31 minecraft:air');m=console.wait(FILL_ACK,timeout,'furnace_clear_slab');v=0 if m[1]is None else int(m[1]);need(0<=v<=18432,'unexpected clear count');clears.append(v)
    set_block(console,FLOOR,STONE,timeout);set_block(console,FURNACE,ID+'[facing=north,lit=false]',timeout)
    return {'preload':pre,'settle':sprint(console,40,timeout),'clear_changed_blocks_per_slab':clears}

def insert(console,start,timeout):
    need(stable_time(console,timeout,start)==start,'furnace insertion not frozen');commands=['item replace block 8 201 8 container.0 with minecraft:cobblestone 1','item replace block 8 201 8 container.1 with minecraft:coal 1']
    for cmd in commands:console.send(cmd)
    console.send('say MCHEADLESS_FURNACE_INSERT_BARRIER');console.wait(marker('MCHEADLESS_FURNACE_INSERT_BARRIER'),timeout,'furnace_insert_barrier');after=query_time(console,timeout);need(after==start,'furnace insertion advanced clock')
    return {'commands':commands,'ordered_barrier_verified':True,'game_time_before':start,'game_time_after':after}

def settled(sample):
    need(sample['output_count']==1 and sample['input_count']==0 and sample['fuel_count']==0 and sample['lit']is False and sample['counters']['fuel_remaining']==0 and sample['counters']['cook_spent']==0,'final furnace state not settled')

def timeline(console,timeout,r):
    r['setup']=setup(console,timeout);r['freeze']=freeze(console,timeout);start=r['freeze']['stable_game_time'];schema=discover(console,timeout);r['counter_schema']=schema
    initial=observe(console,'MCHEADLESS_FURNACE_INITIAL',start,schema,timeout,inserted=False);r['initial']=initial
    need(initial['items']==[] and initial['lit']is False and initial['counters']['fuel_remaining']==initial['counters']['cook_spent']==0 and all(initial['counters'][k]==v['initial']for k,v in schema.items()),'initial empty/unlit exact counters mismatch')
    r['insertion']=insert(console,start,timeout);samples=[];r['samples']=samples;offset=0;now=start;ignite=None;complete=None
    sample=observe(console,'MCHEADLESS_FURNACE_STEP_0',now,schema,timeout,inserted=True);sample['offset_ticks']=0;samples.append(sample);need(sample['fuel_count']==sample['input_count']==1 and sample['output_count']==0 and sample['lit']is False,'frozen insertion not observed')
    for k in range(80):
        # Learn boundary from real queried total/spent, not hardcoded vanilla
        # recipe duration. Sample every tick around ignition and completion.
        remaining=sample['counters']['cook_total']-sample['counters']['cook_spent']
        n=1 if ignite is None or complete is not None or remaining<=2 else min(64,remaining-2)
        need(offset+n<=4096,'furnace completion observation exceeds bound')
        st=step_ticks(console,now,n,timeout);prev=sample;now=st['after_game_time'];offset+=n
        sample=observe(console,'MCHEADLESS_FURNACE_STEP_'+str(offset),now,schema,timeout,inserted=True);sample.update(offset_ticks=offset,step=st);samples.append(sample)
        need(sample['fuel_count']<=prev['fuel_count'] and sample['output_count']>=prev['output_count'],'furnace inventory reversed')
        if sample['lit']and ignite is None:
            ignite=offset;need(n==1 and sample['fuel_count']==0 and sample['counters']['fuel_remaining']>0,'missing exact ignition/fuel transition')
        if sample['output_count']==1 and complete is None:
            complete=offset;need(ignite is not None and n==1 and prev['output_count']==0 and sample['fuel_count']==0 and sample['input_count']==0,'missing exact completion boundary')
        if complete is not None:
            need(sample['output_count']==1 and sample['input_count']==sample['fuel_count']==0,'completed output unstable')
            if offset>=complete+2:break
        need(ignite is not None or offset<8,'no bounded ignition')
    r['first_ignition_offset_ticks']=ignite;r['first_output_offset_ticks']=complete
    need(ignite is not None and complete is not None and offset>=complete+2,'no bounded complete furnace transition')
    # No claim about precise fuel-out tick: after sampling completion, advance
    # actual server by a sprint derived from the observed remaining counter.
    remaining=sample['counters']['fuel_remaining'];need(remaining<=10000,'fuel settle bound')
    console.send('tick unfreeze');r['unfreeze_response']=console.wait(UNFREEZE,timeout,'furnace_unfreeze')['message'];r['settle_remaining_fuel']=sprint(console,remaining+20,timeout);r['final_freeze']=freeze(console,timeout)
    final=observe(console,'MCHEADLESS_FURNACE_FINAL',r['final_freeze']['stable_game_time'],schema,timeout,inserted=True);settled(final);r['final']=final
    return schema

# Focused closed NBT read; exact tag IDs for known Items and discovered counter
# types, strict coordinates and pinned version; no arbitrary NBT export.
def ascii_string(r):
    try:return r.string().decode('ascii')
    except UnicodeError:raise ProbeError('invalid_furnace_nbt_string')from None

def saved_items(raw,t):
    require(t==9,'invalid_furnace_items_tag');r=Reader(raw);typ=r.u8();n=r.length();require((typ==0 and n==0)or typ==10,'invalid_furnace_items_list_type');require(n<=3,'furnace_stack_limit');out={}
    for _ in range(n):
        vals={}
        for typ,k in r.compound(2):
            require(k not in vals,'duplicate_furnace_stack_field')
            if k==b'Slot':require(typ==1,'invalid_furnace_slot_tag');v=r.i8()
            elif k==b'count':require(typ==3,'invalid_furnace_count_tag');v=r.i32()
            elif k==b'id':require(typ==8,'invalid_furnace_item_tag');v=ascii_string(r)
            else:raise ProbeError('unexpected_furnace_item_field')
            vals[k]=v
        require(set(vals)=={b'Slot',b'count',b'id'} and vals[b'Slot']in SLOTS and vals[b'Slot']not in out and vals[b'count']==1 and SLOTS[vals[b'Slot']]==vals[b'id'],'bad_saved_furnace_stack');slot=vals[b'Slot'];out[slot]={'slot':slot,'count':1,'id':vals[b'id']}
    require(r.pos==len(r.data),'trailing_saved_furnace_items');return [out[k]for k in sorted(out)]

def saved_counter(data,t,tag):
    if tag=='short':require(t==2 and len(data)==2,'wrong_saved_short_counter');v=struct.unpack('>h',data)[0]
    else:require(tag=='int'and t==3 and len(data)==4,'wrong_saved_int_counter');v=struct.unpack('>i',data)[0]
    require(0<=v<=100000,'saved_furnace_counter_outside_bound');return v

def read_entities(data,cx,cz,schema):
    r=Reader(data);require(r.u8()==10,'invalid_nbt_root');r.string();seen_be=False;coords={};version=None;status=None;found={};names={d['name'].encode():k for k,d in schema.items()}
    for typ,k in r.compound(1):
        if k in (b'xPos',b'zPos'):require(typ==3 and k not in coords,'bad_entity_chunk_pos');coords[k]=r.i32()
        elif k==b'DataVersion':require(typ==3 and version is None,'bad_entity_data_version');version=r.i32()
        elif k==b'Status':require(typ==8 and status is None,'bad_entity_chunk_status');status=ascii_string(r)
        elif k==b'block_entities':
            require(typ==9 and not seen_be,'bad_block_entities_tag');seen_be=True;item=r.u8();n=r.length();require((item==0 and n==0)or item==10,'bad_block_entities_list');require(n<=4096,'entity_count_limit')
            for _ in range(n):
                vals={};seen=set();payloads={}
                for t,key in r.compound(3):
                    require(key not in seen,'duplicate_furnace_entity_key');seen.add(key)
                    if key in (b'x',b'y',b'z'):require(t==3,'bad_entity_position_tag');vals[key]=r.i32()
                    elif key==b'id':require(t==8,'bad_entity_id_tag');vals[key]=ascii_string(r)
                    else:
                        a=r.pos;r.skip(t,4)
                        if key==b'Items' or key in names:payloads[key]=(t,a,r.pos)
                require(all(k in vals for k in (b'x',b'y',b'z',b'id')),'missing_entity_identity');p=tuple(vals[k]for k in (b'x',b'y',b'z'));ident=vals[b'id'];require(id_ok(ident)and p[0]//16==cx and p[2]//16==cz,'bad_entity_identity')
                if not all(lo<=v<=hi for lo,v,hi in zip(MIN,p,MAX)):continue
                require(p==FURNACE and p not in found and ident==ID and b'LootTable'not in seen and b'LootTableSeed'not in seen,'unexpected_margin_entity');require(b'Items'in payloads and all(k in payloads for k in names),'missing_saved_furnace_fields')
                t,a,b=payloads[b'Items'];items=saved_items(r.data[a:b],t);c={}
                for name,k in names.items():t,a,b=payloads[name];c[k]=saved_counter(r.data[a:b],t,schema[k]['tag'])
                found[p]={'id':ident,'position':list(p),'items':items,'counters':c}
        else:r.skip(typ,2)
    require(r.pos==len(r.data)and coords=={b'xPos':cx,b'zPos':cz}and version==4440 and status=='minecraft:full'and seen_be,'bad_pinned_full_entity_metadata');return found

def audit_saved(work,phase,schema,final):
    region=Path(work)/'smoke-world'/'region';expected={FLOOR:(STONE,{}),FURNACE:(ID,{'facing':'north','lit':'false'})};cells=nonair=0;entities={}
    for cz in range(-1,2):
        for cx in range(-1,2):
            raw=read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz);parts=parse_chunk(raw,cx,cz);got=read_entities(raw,cx,cz,schema);need(not(set(got)&set(entities)),'duplicate closed furnace block entity');entities.update(got)
            for sy in range(11,14):
                b=parts.get(sy);need(b is not None,'missing closed furnace margin section')
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16);v=b.entries[b.index_at(i)];want=expected.get(p,(AIR,{}));need((v['id'],v['properties'])==want,'closed furnace block mismatch '+str(p));cells+=1;nonair+=want[0]!=AIR
    need(cells==110592 and nonair==2 and set(entities)=={FURNACE},'incomplete furnace closed margin audit');e=entities[FURNACE];need(e['items']==final['items'] and e['counters']==final['counters'],'closed furnace stored items/counters differ from frozen final observation')
    sec=export_section(region,ORIGIN)
    for i,j in enumerate(sec['states']):
        p=(i%16,192+i//256,(i//16)%16);v=sec['palette'][j];need((v['id'],v['properties'])==expected.get(p,(AIR,{})),'closed furnace target mismatch')
    sec['block_entities']=[e];path=Path(work)/f'furnace-private-{phase}-x0-y192-z0.json';raw=json.dumps(sec,ensure_ascii=True,separators=(',',':')).encode();need(len(raw)<=512*1024,'furnace snapshot too large');fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,'wb')as f:f.write(raw)
    return {'phase':phase,'target_cells_verified':4096,'margin_block_cells_verified':cells,'non_air':nonair,'block_entities_verified':1,'items':e['items'],'counters':e['counters'],'snapshot_file':path.name,'sha256':hashlib.sha256(raw).hexdigest()}

def run(args,result,*,test_pin=None):
    work,argv=prepare(args,result,test_pin);result.update(fixture='furnace-temporal',official_tick_docs=DOC_URL,geometry={'origin':list(ORIGIN),'margin_origin':list(MIN),'margin_dimensions':[48]*3,'furnace':list(FURNACE),'floor':list(FLOOR),'furnace_facing':'north','input':{'slot':0,'id':COBBLE,'count':1},'fuel':{'slot':1,'id':COAL,'count':1},'output':{'slot':2,'id':STONE,'count':1}},runs=[])
    schema=None
    for phase in ('temporal','restart'):
        r={'phase':phase};result['runs'].append(r);console=Console(argv,work,phase)
        try:
            r.update(console.ready(args.ready_timeout));r['ready']=True
            if phase=='temporal':r['timeline']={};schema=timeline(console,args.command_timeout,r['timeline']);final=r['timeline']['final']
            else:
                console.send('forceload add -16 -16 31 31');r['settle']=sprint(console,20,args.command_timeout);r['freeze']=freeze(console,args.command_timeout);final=observe(console,'MCHEADLESS_FURNACE_RESTART',r['freeze']['stable_game_time'],schema,args.command_timeout,inserted=True);settled(final);r['restart']=final
            console.send('save-all flush');console.wait(INFO+r'Saved the game\s*$',args.command_timeout,'furnace_save');r['save_flush']=True;r['exit_code']=console.stop(args.command_timeout)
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
