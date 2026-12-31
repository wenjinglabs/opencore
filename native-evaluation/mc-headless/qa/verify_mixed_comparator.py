#!/usr/bin/env python3
"""Independent actual mixed chest comparator oracle: exact typed identities,
authored stage edits, observed outputs, frozen clocks, and final closed NBT.
No max-stack fullness formula assumed.
"""
import argparse,copy,hashlib,json,re
from pathlib import Path
SHA='6bce4ef400e4efaa63a13d5e6f6b500be969ef81';STONE='minecraft:stone';EGG='minecraft:egg';SHOVEL='minecraft:wooden_shovel';AIR='minecraft:air';LIMITS={STONE:64,EGG:16,SHOVEL:1};CHEST=(8,201,8);COMP=(9,201,8);DUST=(10,201,8);LAMP=(11,201,8);FLOORS=tuple((x,200,8)for x in range(8,12))
def item(i,k,n):return {'slot':i,'id':k,'count':n}
TRIPLE=[item(0,STONE,64),item(1,EGG,16),item(2,SHOVEL,1)];FULL=[]
for i in range(27):k=(STONE,EGG,SHOVEL)[i%3];FULL.append(item(i,k,LIMITS[k]))
NEAR=copy.deepcopy(FULL);NEAR[1]['count']=15
STAGES=[('empty',[]),('stone_two',[item(0,STONE,2)]),('egg_two',[item(0,EGG,2)]),('shovel_two',[item(0,SHOVEL,1),item(1,SHOVEL,1)]),('stone64_egg14',[item(0,STONE,64),item(1,EGG,14)]),('stone64_egg15',[item(0,STONE,64),item(1,EGG,15)]),('mixed_triple',TRIPLE),('mixed_near_full',NEAR),('mixed_full',FULL),('empty_again',[]),('mixed_triple_again',TRIPLE)]

def need(ok,why):
    if not ok:raise ValueError(why)
def integer(v,lo=0,hi=2**31-1):return type(v)is int and lo<=v<=hi
def eq(v,w,why):need(type(v)is int and v==w,why)

def inventory(v,expected):
    need(type(v)is list and len(v)<=27,'bad mixed inventory list');prev=-1
    for s in v:
        need(type(s)is dict and set(s)=={'slot','id','count'}and type(s['id'])is str and s['id']in LIMITS and integer(s['slot'],0,26)and integer(s['count'],1,LIMITS[s['id']])and s['slot']>prev,'bad typed mixed item');prev=s['slot']
    need(v==expected,'observed mixed IDs/slots/counts differ from authored stage');return v

def frozen(f):need(type(f)is dict and integer(f.get('stable_game_time'))and type(f.get('response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?frozen\.?',f['response'],re.I)is not None,'missing freeze evidence');return f['stable_game_time']

def sample(s,token,tick,label,expected):
    need(type(s)is dict and s.get('token')==token and s.get('label')==label and s.get('controls_verified')is True and s.get('contents_rechecked')is True,'missing mixed exact sample');
    for k in('game_time','game_time_before','game_time_after'):eq(s.get(k),tick,'mixed sample clock mismatch')
    v=inventory(s.get('items'),expected);eq(s.get('item_count'),sum(x['count']for x in v),'wrong observed mixed item count');eq(s.get('stack_count'),len(v),'wrong mixed stack count');sig=s.get('comparator_output');need(integer(sig,0,15),'bad comparator output type/range');eq(s.get('dust_power'),sig,'wire/BE signal mismatch');need(s.get('comparator_powered')is (sig>0)and s.get('lamp_lit')is (sig>0),'powered/lamp mismatch');return sig

def commands(old,new):
    a={x['slot']:x for x in old};b={x['slot']:x for x in new};out=[]
    for i in range(27):
        if a.get(i)!=b.get(i):v=b.get(i);out.append(f'item replace block 8 201 8 container.{i} with '+(v['id']+' '+str(v['count'])if v else AIR))
    return out

def validate_timeline(t):
    need(type(t)is dict,'missing mixed timeline');setup=t.get('setup');need(type(setup)is dict and type(setup.get('clear_changed_blocks_per_slab'))is list and len(setup['clear_changed_blocks_per_slab'])==6 and all(integer(v,0,18432)for v in setup['clear_changed_blocks_per_slab']),'missing clear evidence');tick=frozen(t.get('initial_freeze'));schema=t.get('counter_schema');need(type(schema)is dict and set(schema)=={'name','tag','initial'}and schema['name']in('OutputSignal','output_signal')and schema['tag']in('int','short','byte')and integer(schema['initial'],0,15),'bad signal schema');samples=t.get('samples');edits=t.get('edits');need(type(samples)is list and len(samples)==len(STAGES)and type(edits)is list and len(edits)==len(STAGES)-1,'bad stage sequence');signals=[]
    for idx,(label,expected)in enumerate(STAGES):
        if idx:
            e=edits[idx-1];need(type(e)is dict and e.get('commands')==commands(STAGES[idx-1][1],expected)and e.get('ordered_barrier_verified')is True and e.get('frozen_inventory_verified')is True,'wrong explicit mixed item edits');eq(e.get('stage_index'),idx,'wrong edit index');eq(e.get('game_time_before'),tick,'bad edit before');eq(e.get('game_time_after'),tick,'mixed edit advanced time');need(type(e.get('unfreeze_response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?(?:running normally|no longer frozen|unfrozen)\.?',e['unfreeze_response'],re.I)is not None,'missing unfreeze');need(type(e.get('settle'))is dict and integer(e['settle'].get('requested_ticks'),40,40),'missing settle request');next_tick=frozen(e.get('freeze'));need(next_tick>tick,'settle did not advance');tick=next_tick
        s=samples[idx];eq(s.get('stage_index'),idx,'wrong sample stage');signals.append(sample(s,'MCHEADLESS_MIXED_COMPARATOR_STAGE_'+str(idx),tick,label,expected))
    eq(schema['initial'],signals[0],'wrong initial discovered signal');need(all(sig==0 for (_,v),sig in zip(STAGES,signals)if not v)and any(sig>0 for (_,v),sig in zip(STAGES,signals)if v),'inert comparator or nonzero empty');need(signals[6]==signals[-1],'identical mixed triple signal changed')
    return {'stage_labels':[k for k,_ in STAGES],'item_counts':[sum(x['count']for x in v)for _,v in STAGES],'stack_counts':[len(v)for _,v in STAGES],'observed_signals':signals,'typed_output_field':schema['name'],'typed_output_tag':schema['tag'],'frozen_settled_samples':len(samples),'formula_assumed':False}

def load_bound(path):
    with Path(path).open('rb')as f:b=f.read(512*1024+1)
    need(len(b)<=512*1024,'file exceeds bound')
    def unique(pairs):
        d={}
        for k,v in pairs:need(k not in d,'duplicate JSON key');d[k]=v
        return d
    return json.loads(b,object_pairs_hook=unique,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite JSON'))),hashlib.sha256(b).hexdigest()

def expected_blocks(sig):
    out={p:{'id':STONE,'properties':{}}for p in FLOORS};out.update({CHEST:{'id':'minecraft:chest','properties':{'facing':'north','type':'single','waterlogged':'false'}},COMP:{'id':'minecraft:comparator','properties':{'facing':'west','mode':'compare','powered':str(sig>0).lower()}},DUST:{'id':'minecraft:redstone_wire','properties':{'east':'side','north':'none','power':str(sig),'south':'none','west':'side'}},LAMP:{'id':'minecraft:redstone_lamp','properties':{'lit':str(sig>0).lower()}}});return out

def verify(report,private_dir):
    need(report.get('status')=='pass'and report.get('fixture')=='mixed-chest-inventory-comparator'and report.get('scope')=='dedicated_server_no_players_no_rendering'and report.get('result_scope')=='observed_mixed_fullness_signal_no_formula_or_tick_assumption'and integer(report.get('schema_version'),1,1),'not successful actual mixed comparator report');j=report.get('jar',{});need(j.get('sha1')==SHA and j.get('version')=='1.21.8'and integer(j.get('size_bytes'),57555044,57555044),'bad pin');g=report.get('geometry',{});need(all(g.get(k)==v for k,v in {'origin':[0,192,0],'margin_origin':[-16,176,-16],'margin_dimensions':[48]*3,'floors':[list(p)for p in FLOORS],'chest':list(CHEST),'comparator':list(COMP),'dust':list(DUST),'lamp':list(LAMP),'comparator_facing':'west','comparator_mode':'compare','slot_count':27,'authored_item_stack_limits':LIMITS,'stages':[{'label':k,'items':v}for k,v in STAGES],'settle_ticks':40}.items()),'wrong mixed comparator geometry/stages');runs=report.get('runs');need(type(runs)is list and len(runs)==2,'missing clean phases');stats=validate_timeline(runs[0]['timeline']);sig=stats['observed_signals'][-1];need(sample(runs[1].get('restart'),'MCHEADLESS_MIXED_COMPARATOR_RESTART',frozen(runs[1].get('freeze')),STAGES[-1][0],TRIPLE)==sig,'restart signal differs');blocks=expected_blocks(sig)
    for r,phase in zip(runs,('temporal','restart')):
        need(r.get('phase')==phase and r.get('reported_server_version')=='1.21.8'and r.get('ready')is True and r.get('save_flush')is True and integer(r.get('exit_code'),0,0),'missing clean actual stage');p=r.get('saved_state',{});name='mixed-comparator-private-'+phase+'-x0-y192-z0.json';need(p.get('phase')==phase and p.get('snapshot_file')==name and p.get('live_saved_exact')is True and p.get('output_tag')==stats['typed_output_tag'],'wrong saved proof linkage')
        for k,v in (('target_cells_verified',4096),('margin_block_cells_verified',110592),('non_air',8),('block_entities_verified',2),('item_count',81),('stack_count',3),('output_signal',sig)):eq(p.get(k),v,'wrong saved counts')
        s,digest=load_bound(Path(private_dir)/name);need(digest==p.get('sha256'),'saved digest mismatch');need(integer(s.get('schema_version'),1,1)and s.get('origin')==[0,192,0]and s.get('dimensions')==[16]*3 and s.get('order')=='x-fastest,z-next,y-last'and s.get('properties_preserved')is True,'bad section metadata');pal=s.get('palette');ix=s.get('states');need(type(pal)is list and 1<=len(pal)<=4096 and type(ix)is list and len(ix)==4096,'bad section buffers')
        for i,j in enumerate(ix):
            need(integer(j,0,len(pal)-1),'bad palette index');need(pal[j]==blocks.get((i%16,192+i//256,(i//16)%16),{'id':AIR,'properties':{}}),'closed mixed target state mismatch')
        be=s.get('block_entities');need(type(be)is list and len(be)==2,'missing saved mixed BEs');h,c=be;need(type(h)is dict and set(h)=={'id','position','items'}and h['id']=='minecraft:chest'and h['position']==list(CHEST),'wrong saved chest identity');inventory(h['items'],TRIPLE);need(type(c)is dict and set(c)=={'id','position','signal','signal_field','signal_tag'}and c['id']=='minecraft:comparator'and c['position']==list(COMP)and c['signal_field']==stats['typed_output_field']and c['signal_tag']==stats['typed_output_tag'],'wrong saved comparator identity/field');eq(c['signal'],sig,'wrong saved comparator signal')
    return {'status':'actual_reference_observed_exact',**stats,'clean_runs':2,'final_item_count':81,'final_stack_count':3,'final_comparator_output':sig,'saved_target_cells_verified':8192,'reported_margin_block_cells_verified':221184,'saved_block_entities_verified':4}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--report',required=True);p.add_argument('--private-dir',required=True);a=p.parse_args()
    try:r,_=load_bound(a.report);print(json.dumps(verify(r,a.private_dir),sort_keys=True));return 0
    except (ValueError,KeyError,TypeError,OSError)as e:print(json.dumps({'status':'failed','error':str(e)[:200]}));return 1
if __name__=='__main__':raise SystemExit(main())
