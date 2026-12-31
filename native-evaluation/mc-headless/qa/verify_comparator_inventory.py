#!/usr/bin/env python3
"""Independent actual chest comparator observed inventory/signal verifier.
No fullness formula or update timing claim, exact per-slot edits/samples and
closed final/restart block+typed NBT evidence; reject inert setup.
"""
import argparse,hashlib,json,re
from pathlib import Path
SHA='6bce4ef400e4efaa63a13d5e6f6b500be969ef81';CHEST=(8,201,8);COMP=(9,201,8);DUST=(10,201,8);LAMP=(11,201,8);FLOORS=tuple((x,200,8)for x in range(8,12));STONE='minecraft:stone';AIR='minecraft:air';TOTALS=(0,1,64,123,124,864,1727,1728,0,124);CHEST_PROPS={'facing':'north','type':'single','waterlogged':'false'};FACING='west'

def need(ok,why):
    if not ok:raise ValueError(why)
def integer(v,lo=0,hi=2**31-1):return type(v)is int and lo<=v<=hi
def eq(v,w,why):need(type(v)is int and v==w,why)
def expected_items(n):return [{'slot':i,'count':min(64,n-i*64),'id':STONE}for i in range((n+63)//64)]

def items(v,n):
    need(type(v)is list and len(v)<=27,'bad item list');prev=-1
    for s in v:
        need(type(s)is dict and set(s)=={'slot','count','id'}and integer(s['slot'],0,26)and integer(s['count'],1,64)and s['id']==STONE and s['slot']>prev,'bad typed chest slot/count');prev=s['slot']
    need(v==expected_items(n),'chest slots differ from authored inventory');return v

def frozen(f):need(type(f)is dict and integer(f.get('stable_game_time'))and type(f.get('response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?frozen\.?',f['response'],re.I)is not None,'missing freeze evidence');return f['stable_game_time']

def sample(s,token,tick,total):
    need(type(s)is dict and s.get('token')==token and s.get('controls_verified')is True and s.get('contents_rechecked')is True,'missing comparator sample controls/recheck')
    for k in ('game_time','game_time_before','game_time_after'):eq(s.get(k),tick,'wrong frozen clock')
    eq(s.get('target_stone_count'),total,'wrong target count');eq(s.get('stone_count'),total,'wrong observed count');items(s.get('items'),total);sig=s.get('comparator_output');need(integer(sig,0,15),'bad typed observed signal');eq(s.get('dust_power'),sig,'wire and comparator BE disagree');need(s.get('comparator_powered')is (sig>0)and s.get('lamp_lit')is (sig>0),'powered/lamp disagree')
    return sig

def edit_commands(old,new):
    a={x['slot']:x['count']for x in expected_items(old)};b={x['slot']:x['count']for x in expected_items(new)}
    return [f'item replace block 8 201 8 container.{i} with '+(STONE+' '+str(b[i])if i in b else AIR)for i in range(27)if a.get(i,0)!=b.get(i,0)]

def validate_timeline(t):
    need(type(t)is dict,'missing comparator timeline');setup=t.get('setup');need(type(setup)is dict and type(setup.get('clear_changed_blocks_per_slab'))is list and len(setup['clear_changed_blocks_per_slab'])==6 and all(integer(v,0,18432)for v in setup['clear_changed_blocks_per_slab']),'missing clear evidence');tick=frozen(t.get('initial_freeze'));schema=t.get('counter_schema');need(type(schema)is dict and set(schema)=={'name','tag','initial'}and schema.get('name')in('OutputSignal','output_signal')and schema.get('tag')in('byte','short','int')and integer(schema.get('initial'),0,15),'bad comparator output schema');samples=t.get('samples');edits=t.get('edits');need(type(samples)is list and len(samples)==len(TOTALS)and type(edits)is list and len(edits)==len(TOTALS)-1,'bad stage sequence');signals=[]
    for idx,total in enumerate(TOTALS):
        if idx:
            e=edits[idx-1];need(type(e)is dict and e.get('commands')==edit_commands(TOTALS[idx-1],total)and e.get('ordered_barrier_verified')is True and e.get('frozen_inventory_verified')is True,'bad exact authored slot edit');eq(e.get('previous_total'),TOTALS[idx-1],'wrong previous total');eq(e.get('target_total'),total,'wrong edit target');eq(e.get('game_time_before'),tick,'wrong edit before time');eq(e.get('game_time_after'),tick,'edit advanced time');need(type(e.get('unfreeze_response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?(?:running normally|no longer frozen|unfrozen)\.?',e['unfreeze_response'],re.I)is not None,'missing unfreeze response');need(type(e.get('settle'))is dict and integer(e['settle'].get('requested_ticks'),40,40),'missing settle request');new_tick=frozen(e.get('freeze'));need(new_tick>tick,'settle did not advance game time');tick=new_tick
        s=samples[idx];eq(s.get('stage_index'),idx,'bad stage index');signals.append(sample(s,'MCHEADLESS_COMPARATOR_STAGE_'+str(idx),tick,total))
    eq(schema.get('initial'),signals[0],'initial output discovery differs');need(all(sig==0 for n,sig in zip(TOTALS,signals)if n==0),'nonzero output with empty chest');need(any(sig>0 for n,sig in zip(TOTALS,signals)if n>0),'inert comparator: no observed inventory-linked positive output');need(signals[4]==signals[-1],'repeated equal inventory output differs')
    return {'observed_totals':list(TOTALS),'observed_signals':signals,'typed_output_field':schema['name'],'typed_output_tag':schema['tag'],'frozen_settled_samples':len(samples),'formula_assumed':False}

def load_bound(path):
    with Path(path).open('rb')as f:b=f.read(512*1024+1)
    need(len(b)<=512*1024,'file cap exceeded')
    def unique(pairs):
        d={}
        for k,v in pairs:need(k not in d,'duplicate JSON key');d[k]=v
        return d
    return json.loads(b,object_pairs_hook=unique,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite JSON'))),hashlib.sha256(b).hexdigest()

def expected_blocks(signal):
    out={p:{'id':STONE,'properties':{}}for p in FLOORS};out.update({CHEST:{'id':'minecraft:chest','properties':CHEST_PROPS},COMP:{'id':'minecraft:comparator','properties':{'facing':FACING,'mode':'compare','powered':str(signal>0).lower()}},DUST:{'id':'minecraft:redstone_wire','properties':{'east':'side','north':'none','power':str(signal),'south':'none','west':'side'}},LAMP:{'id':'minecraft:redstone_lamp','properties':{'lit':str(signal>0).lower()}}});return out

def verify(report,private_dir):
    need(report.get('status')=='pass'and report.get('scope')=='dedicated_server_no_players_no_rendering'and report.get('fixture')=='chest-inventory-comparator'and report.get('result_scope')=='observed_fullness_signal_no_formula_or_tick_assumption'and integer(report.get('schema_version'),1,1),'not actual comparator reference');j=report.get('jar',{});need(j.get('sha1')==SHA and j.get('version')=='1.21.8'and integer(j.get('size_bytes'),57555044,57555044),'bad official pin');g=report.get('geometry',{});need(all(g.get(k)==v for k,v in {'origin':[0,192,0],'margin_origin':[-16,176,-16],'margin_dimensions':[48]*3,'floors':[list(p)for p in FLOORS],'chest':list(CHEST),'comparator':list(COMP),'dust':list(DUST),'lamp':list(LAMP),'comparator_facing':FACING,'comparator_mode':'compare','item':STONE,'slot_count':27,'stack_limit':64,'target_totals':list(TOTALS),'settle_ticks':40}.items()),'wrong comparator geometry');runs=report.get('runs');need(type(runs)is list and len(runs)==2,'missing two clean stages');stats=validate_timeline(runs[0]['timeline']);sig=stats['observed_signals'][-1];restart=runs[1].get('restart');need(sample(restart,'MCHEADLESS_COMPARATOR_RESTART',frozen(runs[1].get('freeze')),TOTALS[-1])==sig,'restart signal differs');exp=expected_blocks(sig)
    for r,phase in zip(runs,('temporal','restart')):
        need(r.get('phase')==phase and r.get('reported_server_version')=='1.21.8'and r.get('ready')is True and r.get('save_flush')is True and integer(r.get('exit_code'),0,0),'missing clean actual stage');p=r.get('saved_state',{});name='comparator-private-'+phase+'-x0-y192-z0.json';need(p.get('phase')==phase and p.get('snapshot_file')==name and p.get('live_saved_exact')is True and p.get('output_tag')==stats['typed_output_tag'],'bad saved proof linkage');
        for k,v in (('target_cells_verified',4096),('margin_block_cells_verified',110592),('non_air',8),('block_entities_verified',2),('stone_count',TOTALS[-1]),('output_signal',sig)):eq(p.get(k),v,'wrong saved aggregate')
        s,digest=load_bound(Path(private_dir)/name);need(digest==p.get('sha256'),'saved digest mismatch');need(integer(s.get('schema_version'),1,1)and s.get('origin')==[0,192,0]and s.get('dimensions')==[16]*3 and s.get('properties_preserved')is True and s.get('order')=='x-fastest,z-next,y-last','bad section metadata');pal=s.get('palette');ix=s.get('states');need(type(pal)is list and 1<=len(pal)<=4096 and type(ix)is list and len(ix)==4096,'bad section buffers')
        for i,j in enumerate(ix):
            need(integer(j,0,len(pal)-1),'invalid palette index');need(pal[j]==exp.get((i%16,192+i//256,(i//16)%16),{'id':AIR,'properties':{}}),'closed block state mismatch')
        be=s.get('block_entities');need(type(be)is list and len(be)==2,'missing saved chest/comparator entities');ch,co=be;need(type(ch)is dict and set(ch)=={'id','position','items'}and ch['id']=='minecraft:chest'and ch['position']==list(CHEST),'wrong chest entity');items(ch['items'],TOTALS[-1]);need(type(co)is dict and set(co)=={'id','position','signal','signal_field','signal_tag'}and co['id']=='minecraft:comparator'and co['position']==list(COMP)and co['signal_field']==stats['typed_output_field']and co['signal_tag']==stats['typed_output_tag'],'wrong comparator entity');eq(co['signal'],sig,'saved entity signal differs')
    return {'status':'actual_reference_observed_exact',**stats,'clean_runs':2,'saved_target_cells_verified':8192,'reported_margin_block_cells_verified':221184,'saved_block_entities_verified':4,'final_stone_count':TOTALS[-1],'final_output_signal':sig}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--report',required=True);p.add_argument('--private-dir',required=True);a=p.parse_args()
    try:r,_=load_bound(a.report);print(json.dumps(verify(r,a.private_dir),sort_keys=True));return 0
    except (ValueError,KeyError,TypeError,OSError)as e:print(json.dumps({'status':'failed','error':str(e)[:200]}));return 1
if __name__=='__main__':raise SystemExit(main())
