#!/usr/bin/env python3
"""Independent actual furnace timeline and closed storage validator.
No assumed recipe/fuel constants; check typed observed counters, step ranges,
exact ignition/completion samples, inventory conservation and closed data.
"""
import argparse,hashlib,json,re
from pathlib import Path
SHA='6bce4ef400e4efaa63a13d5e6f6b500be969ef81';ID='minecraft:furnace';SLOTS={0:'minecraft:cobblestone',1:'minecraft:coal',2:'minecraft:stone'}
FIELDS={'cook_spent':'cooking_time_spent','cook_total':'cooking_total_time','fuel_remaining':'lit_time_remaining','fuel_total':'lit_total_time'}

def need(ok,why):
    if not ok:raise ValueError(why)
def integer(v,lo=0,hi=2**31-1):return type(v)is int and lo<=v<=hi
def eq(v,w,why):need(type(v)is int and v==w,why)

def items(v):
    need(type(v)is list and len(v)<=3,'bad furnace items list');counts=[0,0,0];previous=-1
    for s in v:
        need(type(s)is dict and set(s)=={'slot','count','id'} and integer(s['slot'],0,2)and integer(s['count'],1,1)and s['id']==SLOTS[s['slot']]and s['slot']>previous,'bad furnace slot/count/id');previous=s['slot'];counts[s['slot']]=1
    return tuple(counts)
def validate_counter(v):
    need(type(v)is dict and set(v)==set(FIELDS) and all(integer(n,0,100000)for n in v.values())and v['cook_spent']<=v['cook_total']and v['fuel_remaining']<=v['fuel_total'],'bad counter data');return v

def validate_sample(s,token,tick,total):
    need(type(s)is dict and s.get('token')==token and s.get('controls_verified')is True and s.get('contents_rechecked')is True and type(s.get('lit'))is bool,'missing exact frozen sample controls')
    for k in ('game_time','game_time_before','game_time_after'):eq(s.get(k),tick,'clock bracket mismatch')
    counts=items(s.get('items'));need(counts[0]+counts[2]==total,'input/output conservation mismatch');
    for k,c in zip(('input_count','fuel_count','output_count'),counts):eq(s.get(k),c,'reported slot total mismatch')
    c=validate_counter(s.get('counters'));return counts,c

def frozen(f):
    need(type(f)is dict and integer(f.get('stable_game_time'))and type(f.get('response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?frozen\.?',f['response'],re.I)is not None,'missing freeze evidence');return f['stable_game_time']

def validate_step(s,before,after):
    n=after-before;need(integer(n,1,64) and type(s)is dict and s.get('request')==f'tick step {n}t'and type(s.get('response'))is str and re.fullmatch(r'(?:Stepping(?: the game)?(?: for)?|(?:The )?game is stepping(?: for)?) '+str(n)+r' tick(?:s|\(s\))?\.?',s['response'],re.I)is not None,'bad exact step response');eq(s.get('requested_ticks'),n,'bad request count');eq(s.get('before_game_time'),before,'bad before time');eq(s.get('after_game_time'),after,'bad after time');eq(s.get('stable_game_time'),after,'bad refreeze time')

def settled(s,token,tick):
    v,c=validate_sample(s,token,tick,1);need(v==(0,0,1)and s['lit']is False and c['fuel_remaining']==c['cook_spent']==0,'final furnace state not settled');return c

def validate_timeline(t):
    need(type(t)is dict,'missing furnace timeline');start=frozen(t.get('freeze'));schema=t.get('counter_schema');need(type(schema)is dict and set(schema)==set(FIELDS),'missing version counter schema')
    for k,n in FIELDS.items():
        d=schema[k];need(type(d)is dict and set(d)=={'name','tag','initial'}and d['name']==n and d['tag']in ('short','int')and integer(d['initial'],0,100000),'bad counter schema')
    setup=t.get('setup');need(type(setup)is dict and type(setup.get('clear_changed_blocks_per_slab'))is list and len(setup['clear_changed_blocks_per_slab'])==6 and all(integer(i,0,18432)for i in setup['clear_changed_blocks_per_slab']),'no clear proof')
    initial=t.get('initial');v,c=validate_sample(initial,'MCHEADLESS_FURNACE_INITIAL',start,0);need(v==(0,0,0)and initial['lit']is False and c['fuel_remaining']==c['cook_spent']==0 and all(c[k]==schema[k]['initial']for k in FIELDS),'wrong initial state')
    ins=t.get('insertion');need(type(ins)is dict and ins.get('commands')==['item replace block 8 201 8 container.0 with minecraft:cobblestone 1','item replace block 8 201 8 container.1 with minecraft:coal 1']and ins.get('ordered_barrier_verified')is True,'wrong insertion evidence');eq(ins.get('game_time_before'),start,'bad insertion pretime');eq(ins.get('game_time_after'),start,'bad insertion posttime')
    samples=t.get('samples');need(type(samples)is list and 4<=len(samples)<=81,'bad samples length');ignite=done=None;prev=None;off_before=0;initial_fuel=None;cook_total=None;boundary=None
    for i,s in enumerate(samples):
        off=s.get('offset_ticks');need(integer(off,0,4096),'bad sample offset');v,c=validate_sample(s,'MCHEADLESS_FURNACE_STEP_'+str(off),start+off,1)
        if i==0:need(off==0 and v==(1,1,0)and s['lit']is False and 'step'not in s,'bad frozen post-insert state')
        else:
            validate_step(s.get('step'),start+off_before,start+off);need(v[1]<=prev['fuel_count']and v[2]>=prev['output_count'],'inventory reversal')
        if s['lit']and ignite is None:
            need(i>0 and off==off_before+1 and v[1]==0 and c['fuel_remaining']>0,'missing exact ignition/fuel transition');ignite=off;initial_fuel=c['fuel_total'];cook_total=c['cook_total']
        if v[2]and done is None:
            need(ignite is not None and i>0 and off==off_before+1 and prev['output_count']==0 and v==(0,0,1),'missing exact completion boundary');done=off;boundary={'before_offset':off_before,'before_counters':prev['counters'],'after_offset':off,'after_counters':c}
        if done is not None:need(v==(0,0,1),'unstable completed output')
        prev=s;off_before=off
    need(ignite is not None and done is not None and off_before==done+2,'incomplete observed furnace timeline');eq(t.get('first_ignition_offset_ticks'),ignite,'wrong ignition summary');eq(t.get('first_output_offset_ticks'),done,'wrong completion summary')
    need(type(t.get('unfreeze_response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?(?:running normally|no longer frozen|unfrozen)\.?',t['unfreeze_response'],re.I)is not None,'missing settle unfreeze');sprint=t.get('settle_remaining_fuel');need(type(sprint)is dict,'missing final fuel settle');eq(sprint.get('requested_ticks'),samples[-1]['counters']['fuel_remaining']+20,'fuel settle not derived from observed counter');ft=frozen(t.get('final_freeze'));need(ft>start+off_before,'final clock did not advance');final=t.get('final');fc=settled(final,'MCHEADLESS_FURNACE_FINAL',ft)
    for observation in [initial,*samples,final]:
        cv=observation['counters'];need(all(cv[k]<=32767 for k,d in schema.items() if d['tag']=='short'),'value outside observed short tag range')
    return {'frozen_samples':len(samples)+2,'sampled_steps':len(samples)-1,'first_ignition_offset_ticks':ignite,'first_output_offset_ticks':done,'observed_cook_total':cook_total,'observed_fuel_total':initial_fuel,'completion_boundary':boundary,'final_counters':fc,'counter_tags':{k:d['tag']for k,d in schema.items()}}

def load_bound(path):
    with Path(path).open('rb')as f:data=f.read(512*1024+1)
    need(len(data)<=512*1024,'file cap exceeded')
    def unique(pairs):
        d={}
        for k,v in pairs:need(k not in d,'duplicate JSON key');d[k]=v
        return d
    return json.loads(data,object_pairs_hook=unique,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite JSON'))),hashlib.sha256(data).hexdigest()

def verify(report,private_dir):
    need(report.get('status')=='pass'and report.get('scope')=='dedicated_server_no_players_no_rendering'and report.get('fixture')=='furnace-temporal'and integer(report.get('schema_version'),1,1),'not a successful actual furnace report');jar=report.get('jar',{});need(jar.get('sha1')==SHA and jar.get('version')=='1.21.8'and integer(jar.get('size_bytes'),57555044,57555044),'incorrect pin')
    geom=report.get('geometry',{});need(all(geom.get(k)==v for k,v in {'origin':[0,192,0],'margin_origin':[-16,176,-16],'margin_dimensions':[48]*3,'furnace':[8,201,8],'floor':[8,200,8],'furnace_facing':'north','input':{'slot':0,'id':SLOTS[0],'count':1},'fuel':{'slot':1,'id':SLOTS[1],'count':1},'output':{'slot':2,'id':SLOTS[2],'count':1}}.items()),'wrong geometry')
    runs=report.get('runs');need(type(runs)is list and len(runs)==2,'missing clean run pair');stats=validate_timeline(runs[0]['timeline']);restart=runs[1]['restart'];rc=settled(restart,'MCHEADLESS_FURNACE_RESTART',frozen(runs[1].get('freeze')))
    for r,phase,final in zip(runs,('temporal','restart'),(runs[0]['timeline']['final'],restart)):
        need(r.get('phase')==phase and r.get('reported_server_version')=='1.21.8'and r.get('ready')is True and r.get('save_flush')is True and integer(r.get('exit_code'),0,0),'not clean actual run');proof=r.get('saved_state',{});name='furnace-private-'+phase+'-x0-y192-z0.json';need(proof.get('phase')==phase and proof.get('snapshot_file')==name,'missing snapshot linkage')
        for k,v in (('target_cells_verified',4096),('margin_block_cells_verified',110592),('non_air',2),('block_entities_verified',1)):eq(proof.get(k),v,'wrong saved audit count')
        need(items(proof.get('items'))==(0,0,1)and validate_counter(proof.get('counters'))==final['counters'],'saved aggregate inventory/counter differs');s,digest=load_bound(Path(private_dir)/name);need(digest==proof.get('sha256'),'snapshot digest mismatch')
        need(integer(s.get('schema_version'),1,1)and s.get('origin')==[0,192,0]and s.get('dimensions')==[16]*3 and s.get('order')=='x-fastest,z-next,y-last'and s.get('properties_preserved')is True,'wrong section metadata')
        pal=s.get('palette');ix=s.get('states');need(type(pal)is list and 1<=len(pal)<=4096 and type(ix)is list and len(ix)==4096,'bad section buffer')
        for i,j in enumerate(ix):
            need(integer(j,0,len(pal)-1),'bad palette index');p=(i%16,192+i//256,(i//16)%16);want={'id':'minecraft:air','properties':{}}
            if p==(8,200,8):want={'id':'minecraft:stone','properties':{}}
            elif p==(8,201,8):want={'id':ID,'properties':{'facing':'north','lit':'false'}}
            need(pal[j]==want,'closed block mismatch')
        be=s.get('block_entities');need(type(be)is list and len(be)==1 and type(be[0])is dict and set(be[0])=={'id','position','items','counters'}and be[0]['id']==ID and be[0]['position']==[8,201,8]and items(be[0]['items'])==(0,0,1)and validate_counter(be[0]['counters'])==final['counters'],'wrong stored furnace entity')
    return {'status':'actual_reference_exact',**stats,'restart_counters':rc,'clean_runs':2,'saved_target_cells_verified':8192,'reported_margin_block_cells_verified':221184,'saved_block_entities_verified':2,'output_stone_persisted':1}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--report',required=True);p.add_argument('--private-dir',required=True);a=p.parse_args()
    try:r,_=load_bound(a.report);print(json.dumps(verify(r,a.private_dir),sort_keys=True));return 0
    except (ValueError,KeyError,TypeError,OSError)as e:print(json.dumps({'status':'failed','error':str(e)[:200]}));return 1
if __name__=='__main__':raise SystemExit(main())
