#!/usr/bin/env python3
"""Independent actual chain report validation; no assumed transfer cadence or
within-game-tick execution ordering. Check each observed edge balance and
closed three-container snapshots. Synthetic scope never accepted as actual.
"""
import argparse,hashlib,json,re
from pathlib import Path
SHA='6bce4ef400e4efaa63a13d5e6f6b500be969ef81';N=4;ITEM='minecraft:stone';A=(8,201,8);B=(9,201,8);C=(10,201,8);FLOORS=((8,200,8),(9,200,8),(10,200,8));HOPPER=('minecraft:hopper',{'enabled':'true','facing':'east'});CHEST=('minecraft:chest',{'facing':'north','type':'single','waterlogged':'false'})

def need(ok,why):
    if not ok:raise ValueError(why)
def integer(v,lo=0,hi=2**31-1):return type(v)is int and lo<=v<=hi
def eq(v,w,why):need(type(v)is int and v==w,why)

def items(v):
    need(type(v)is list and len(v)<=1,'bad chain stack list')
    if not v:return 0
    s=v[0];need(type(s)is dict and set(s)=={'slot','id','count'}and integer(s['slot'],0,0)and integer(s['count'],1,N)and s['id']==ITEM,'invalid typed stack');return s['count']

def frozen(f):
    need(type(f)is dict and integer(f.get('stable_game_time'))and type(f.get('response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?frozen\.?',f['response'],re.I)is not None,'missing frozen time evidence');return f['stable_game_time']

def sample(s,token,tick,total):
    need(type(s)is dict and s.get('token')==token and s.get('controls_verified')is True and s.get('contents_rechecked')is True,'bad sample controls/recheck')
    for k in ('game_time','game_time_before','game_time_after'):eq(s.get(k),tick,'sample clock mismatch')
    vals=[]
    for k in ('a','b','chest'):
        n=items(s.get(k+'_items'));eq(s.get(k+'_count'),n,'reported count mismatch');vals.append(n)
        if k!='chest':need(integer(s.get(k+'_cooldown'),-1,80),'bad typed hopper cooldown')
    need(sum(vals)==total,'chain item conservation mismatch');return tuple(vals)

def settled(s,token,tick):need(sample(s,token,tick,N)==(0,0,N)and integer(s.get('a_cooldown'),0,0)and integer(s.get('b_cooldown'),0,0),'bad settled chain state')

def validate_timeline(t):
    need(type(t)is dict,'bad chain timeline');start=frozen(t.get('freeze'));setup=t.get('setup');need(type(setup)is dict and setup.get('container_placement_order')==['chest','a','b']and type(setup.get('clear_changed_blocks_per_slab'))is list and len(setup['clear_changed_blocks_per_slab'])==6 and all(integer(v,0,18432)for v in setup['clear_changed_blocks_per_slab']),'missing geometry setup')
    need(sample(t.get('initial'),'MCHEADLESS_CHAIN_INITIAL',start,0)==(0,0,0),'not initially empty');ins=t.get('insertion');need(type(ins)is dict and ins.get('request')=='item replace block 8 201 8 container.0 with minecraft:stone 4'and ins.get('ordered_barrier_verified')is True,'wrong insertion evidence');eq(ins.get('game_time_before'),start,'bad insertion pretime');eq(ins.get('game_time_after'),start,'bad insertion posttime')
    samples=t.get('samples');need(type(samples)is list and 4<=len(samples)<=97,'bad chain sample count');old=(N,0,0);to_b=[];to_c=[];both=[];a_empty=drained=None
    for off,s in enumerate(samples):
        v=sample(s,'MCHEADLESS_CHAIN_STEP_'+str(off),start+off,N);eq(s.get('offset_ticks'),off,'bad sample offset')
        if off==0:need(v==old and 'step'not in s,'bad postinsert state')
        else:
            st=s.get('step');need(type(st)is dict and st.get('request')=='tick step 1t'and type(st.get('response'))is str and re.fullmatch(r'(?:Stepping(?: the game)?(?: for)?|(?:The )?game is stepping(?: for)?) 1 tick(?:s|\(s\))?\.?',st['response'],re.I)is not None,'bad exact step ack');eq(st.get('before_game_time'),start+off-1,'bad before step');eq(st.get('after_game_time'),start+off,'bad after step');eq(st.get('stable_game_time'),start+off,'bad refreeze')
        a=old[0]-v[0];c=v[2]-old[2];need(a in(0,1)and c in(0,1)and v[1]==old[1]+a-c,'edge balance mismatch');eq(s.get('observed_a_out'),a,'wrong A edge delta');eq(s.get('observed_chest_in'),c,'wrong chest edge delta')
        if a:to_b.append(off)
        if c:to_c.append(off)
        if a and c:both.append(off)
        if a_empty is None and v[0]==0:a_empty=off
        if v[0]==v[1]==0 and drained is None:drained=off
        if drained is not None:need(v==(0,0,N),'drained state not stable')
        old=v
    need(len(to_b)==len(to_c)==N and a_empty is not None and drained is not None and len(samples)==drained+3,'incomplete edge observations');
    for key,arr in (('observed_a_out_offsets_ticks',to_b),('observed_chest_in_offsets_ticks',to_c),('coincident_edge_offsets_ticks',both)):
        claimed=t.get(key);need(type(claimed)is list and all(integer(v)for v in claimed)and claimed==arr,'wrong observed edge summary')
    eq(t.get('first_a_empty_offset_ticks'),a_empty,'bad A emptied offset');eq(t.get('first_drained_offset_ticks'),drained,'bad chain drained offset');need(type(t.get('unfreeze_response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?(?:running normally|no longer frozen|unfrozen)\.?',t['unfreeze_response'],re.I)is not None,'missing final unfreeze');ft=frozen(t.get('final_freeze'));need(ft>start+drained+2,'final freeze did not advance');settled(t.get('final'),'MCHEADLESS_CHAIN_FINAL',ft)
    return {'frozen_temporal_samples':len(samples)+2,'observed_a_out_offsets_ticks':to_b,'observed_chest_in_offsets_ticks':to_c,'coincident_edge_offsets_ticks':both,'first_a_empty_offset_ticks':a_empty,'first_drained_offset_ticks':drained,'a_out_cooldowns':[[samples[i]['a_cooldown'],samples[i]['b_cooldown']]for i in to_b],'chest_in_cooldowns':[[samples[i]['a_cooldown'],samples[i]['b_cooldown']]for i in to_c]}

def load_bound(path):
    with Path(path).open('rb')as f:b=f.read(512*1024+1)
    need(len(b)<=512*1024,'file exceeds cap')
    def unique(pairs):
        d={}
        for k,v in pairs:need(k not in d,'duplicate JSON key');d[k]=v
        return d
    return json.loads(b,object_pairs_hook=unique,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite JSON'))),hashlib.sha256(b).hexdigest()

def validate_saved_cooldowns(proof,be,temporal_samples):
    """Validate observation, not live-equals-saved assumption."""
    pair=[be[0]['transfer_cooldown'],be[1]['transfer_cooldown']];need(all(integer(v,-1,80)for v in pair),'bad saved pair');eq(proof.get('a_cooldown'),pair[0],'A saved cooldown aggregate differs');eq(proof.get('b_cooldown'),pair[1],'B saved cooldown aggregate differs')
    live=proof.get('live_frozen_cooldowns');need(type(live)is list and len(live)==2 and all(integer(v,0,0)for v in live),'live frozen cooldown evidence mismatch');need(proof.get('saved_cooldowns_equal_live')is (pair==live),'saved/live discrepancy classification mismatch')
    matching=[x['offset_ticks']for x in temporal_samples if x['a_items']==be[0]['items']and x['b_items']==be[1]['items']and x['chest_items']==be[2]['items']and [x['a_cooldown'],x['b_cooldown']]==pair];claimed=proof.get('matching_temporal_sample_offsets_ticks');need(type(claimed)is list and all(integer(v)for v in claimed)and claimed==matching,'saved cooldown matching-offset evidence mismatch');return pair,matching

def verify(report,private_dir):
    need(report.get('status')=='pass'and report.get('fixture')=='hopper-chain-temporal'and report.get('scope')=='dedicated_server_no_players_no_rendering'and integer(report.get('schema_version'),1,1)and report.get('result_scope')=='temporal_and_inventories_exact_saved_cooldowns_observed_separately','not actual successful chain report');j=report.get('jar',{});need(j.get('sha1')==SHA and j.get('version')=='1.21.8'and integer(j.get('size_bytes'),57555044,57555044),'wrong pin')
    g=report.get('geometry',{});need(all(g.get(k)==v for k,v in {'origin':[0,192,0],'margin_origin':[-16,176,-16],'margin_dimensions':[48]*3,'floors':[list(p)for p in FLOORS],'hopper_a':list(A),'hopper_b':list(B),'hopper_properties':HOPPER[1],'chest':list(C),'chest_properties':CHEST[1],'insert_item':ITEM,'insert_count':N}.items()),'wrong geometry');runs=report.get('runs');need(type(runs)is list and len(runs)==2,'missing two clean stages');stats=validate_timeline(runs[0]['timeline']);settled(runs[1].get('restart'),'MCHEADLESS_CHAIN_RESTART',frozen(runs[1].get('freeze')))
    expected={p:('minecraft:stone',{})for p in FLOORS};expected.update({A:HOPPER,B:HOPPER,C:CHEST});saved_pairs=[];matches_all=[];temporal_samples=runs[0]['timeline']['samples']
    for r,phase in zip(runs,('temporal','restart')):
        need(r.get('phase')==phase and r.get('reported_server_version')=='1.21.8'and r.get('ready')is True and r.get('save_flush')is True and integer(r.get('exit_code'),0,0),'missing actual clean save/stop');p=r.get('saved_state',{});name='hopper-chain-private-'+phase+'-x0-y192-z0.json';need(p.get('phase')==phase and p.get('snapshot_file')==name,'missing snapshot linkage')
        for k,v in (('target_cells_verified',4096),('margin_block_cells_verified',110592),('non_air',6),('block_entities_verified',3),('a_count',0),('b_count',0),('chest_count',N)):eq(p.get(k),v,'wrong saved proof count')
        s,digest=load_bound(Path(private_dir)/name);need(digest==p.get('sha256'),'snapshot hash mismatch');need(integer(s.get('schema_version'),1,1)and s.get('origin')==[0,192,0]and s.get('dimensions')==[16]*3 and s.get('order')=='x-fastest,z-next,y-last'and s.get('properties_preserved')is True,'bad target section schema');pal=s.get('palette');ix=s.get('states');need(type(pal)is list and 1<=len(pal)<=4096 and type(ix)is list and len(ix)==4096,'bad section buffers')
        for i,j in enumerate(ix):
            need(integer(j,0,len(pal)-1),'bad palette index');v=expected.get((i%16,192+i//256,(i//16)%16),('minecraft:air',{}));need(pal[j]=={'id':v[0],'properties':v[1]},'closed target state mismatch')
        be=s.get('block_entities');need(type(be)is list and len(be)==3,'missing three closed block entity records')
        for e,p,ident,n in zip(be,(A,B,C),(HOPPER[0],HOPPER[0],CHEST[0]),(0,0,N)):
            need(type(e)is dict and set(e)=={'id','position','items','transfer_cooldown'}and e.get('id')==ident and e.get('position')==list(p)and items(e['items'])==n,'closed chain inventory mismatch');need(e['transfer_cooldown']is None if p==C else integer(e['transfer_cooldown'],-1,80),'wrong closed cooldown type/range')
        pair,matching=validate_saved_cooldowns(r['saved_state'],be,temporal_samples);saved_pairs.append(pair);matches_all.append(matching)
    exact=all(pair==[0,0]for pair in saved_pairs);need(report.get('saved_cooldown_persistence_exact')is exact,'top-level saved cooldown classification mismatch')
    return {'status':'actual_reference_timeline_inventory_exact' if exact else 'actual_reference_timeline_inventory_exact_saved_cooldown_discrepancy',**stats,'clean_runs':2,'saved_target_cells_verified':8192,'reported_margin_block_cells_verified':221184,'saved_block_entities_verified':6,'chest_stones_persisted':N,'saved_cooldown_persistence_exact':exact,'live_final_and_restart_cooldowns':[[0,0],[0,0]],'saved_phase_cooldowns':saved_pairs,'matching_temporal_sample_offsets_ticks':matches_all}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--report',required=True);p.add_argument('--private-dir',required=True);a=p.parse_args()
    try:r,_=load_bound(a.report);print(json.dumps(verify(r,a.private_dir),sort_keys=True));return 0
    except (ValueError,KeyError,TypeError,OSError)as e:print(json.dumps({'status':'failed','error':str(e)[:200]}));return 1
if __name__=='__main__':raise SystemExit(main())
