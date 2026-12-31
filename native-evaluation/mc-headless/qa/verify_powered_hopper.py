#!/usr/bin/env python3
"""Independent actual powered hopper timeline + typed storage verifier.
Check phase ticks, enabled/source states, lock/no-transfer, resume deltas;
separately classify saved and live cooldown values, not infer dirty flags.
"""
import argparse,hashlib,json,re
from pathlib import Path
SHA='6bce4ef400e4efaa63a13d5e6f6b500be969ef81';N=4;ITEM='minecraft:stone';HP=(8,201,8);CP=(9,201,8);SOURCE=(7,201,8);FLOORS=((8,200,8),(9,200,8));HOPPER=('minecraft:hopper',{'enabled':'true','facing':'east'});CHEST=('minecraft:chest',{'facing':'north','type':'single','waterlogged':'false'})

def need(ok,why):
    if not ok:raise ValueError(why)
def integer(v,lo=0,hi=2**31-1):return type(v)is int and lo<=v<=hi
def eq(v,w,why):need(type(v)is int and v==w,why)

def items(v):
    need(type(v)is list and len(v)<=1,'bad powered hopper stack list')
    if not v:return 0
    s=v[0];need(type(s)is dict and set(s)=={'slot','count','id'}and integer(s['slot'],0,0)and integer(s['count'],1,N)and s['id']==ITEM,'bad typed stack');return s['count']

def frozen(f):need(type(f)is dict and integer(f.get('stable_game_time'))and type(f.get('response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?frozen\.?',f['response'],re.I)is not None,'missing freeze evidence');return f['stable_game_time']

def sample(s,token,tick,powered,total):
    need(type(s)is dict and s.get('token')==token and s.get('controls_verified')is True and s.get('contents_rechecked')is True and s.get('source_present')is powered and s.get('hopper_enabled')is (not powered),'missing exact powered sample controls')
    for k in ('game_time','game_time_before','game_time_after'):eq(s.get(k),tick,'sample clock mismatch')
    h=items(s.get('hopper_items'));c=items(s.get('chest_items'));eq(s.get('hopper_count'),h,'hopper count mismatch');eq(s.get('chest_count'),c,'chest count mismatch');need(h+c==total and integer(s.get('transfer_cooldown'),-1,80),'inventory conservation or cooldown type mismatch');return h,c

def step(s,before,after):
    st=s.get('step');need(type(st)is dict and st.get('request')=='tick step 1t'and type(st.get('response'))is str and re.fullmatch(r'(?:Stepping(?: the game)?(?: for)?|(?:The )?game is stepping(?: for)?) 1 tick(?:s|\(s\))?\.?',st['response'],re.I)is not None,'missing exact step response');eq(st.get('before_game_time'),before,'bad step before time');eq(st.get('after_game_time'),after,'bad step after time');eq(st.get('stable_game_time'),after,'bad refreeze')

def phase_samples(samples,prefix,start,base,powered,maxn):
    need(type(samples)is list and 1<=len(samples)<=maxn,'bad phase length');out=[]
    for off,s in enumerate(samples):
        tick=start+off;v=sample(s,'MCHEADLESS_POWERED_HOPPER_'+prefix+'_'+str(off),tick,powered,N);eq(s.get('phase_offset_ticks'),off,'bad phase offset');eq(s.get('offset_ticks'),tick-base,'bad global offset')
        if off:step(s,tick-1,tick)
        else:need('step'not in s,'offset0 unexpectedly stepped')
        out.append(v)
    return out

def toggle(t,when,powered):need(type(t)is dict and t.get('source_present')is powered and t.get('response')=='Changed the block at 7, 201, 8','missing power mutation ack');eq(t.get('game_time_before'),when,'bad power mutation before');eq(t.get('game_time_after'),when,'power mutation advanced clock')

def settled(s,token,tick):need(sample(s,token,tick,False,N)==(0,N)and integer(s.get('transfer_cooldown'),-1,0),'bad settled powered hopper sample')

def validate_timeline(t):
    need(type(t)is dict,'bad powered timeline');base=frozen(t.get('freeze'));setup=t.get('setup');need(type(setup)is dict and type(setup.get('clear_changed_blocks_per_slab'))is list and len(setup['clear_changed_blocks_per_slab'])==6 and all(integer(v,0,18432)for v in setup['clear_changed_blocks_per_slab']),'missing bounded clear evidence');need(sample(t.get('initial'),'MCHEADLESS_POWERED_HOPPER_INITIAL',base,False,0)==(0,0),'initial inventories not empty');ins=t.get('insertion');need(type(ins)is dict and ins.get('request')=='item replace block 8 201 8 container.0 with minecraft:stone 4'and ins.get('ordered_barrier_verified')is True,'bad insertion evidence');eq(ins.get('game_time_before'),base,'bad insertion before');eq(ins.get('game_time_after'),base,'insertion advanced clock')
    before=t.get('before_power_samples');before_v=phase_samples(before,'BEFORE',base,base,False,17);first=len(before)-1;need(first>=1 and before_v[-1]==(N-1,1)and all(v==(N,0)for v in before_v[:-1]),'initial first transfer missing');eq(t.get('initial_transfer_offset_ticks'),first,'bad first transfer offset');toggle(t.get('power_on'),base+first,True)
    locked=t.get('powered_samples');lock_v=phase_samples(locked,'LOCKED',base+first,base,True,81);need(all(v==(N-1,1)for v in lock_v),'powered hopper inventory moved');expiry=next((i for i,s in enumerate(locked)if s['transfer_cooldown']<=0),None);need(expiry is not None and all(s['transfer_cooldown']<=0 for s in locked[expiry:])and len(locked)==expiry+3,'locked cooldown expiry/hold missing');eq(t.get('first_powered_cooldown_nonpositive_phase_offset_ticks'),expiry,'wrong expiry offset');eq(t.get('powered_hold_after_expiry_ticks'),2,'wrong hold')
    release=base+first+len(locked)-1;toggle(t.get('power_off'),release,False)
    resumed=t.get('resume_samples');rv=phase_samples(resumed,'RESUME',release,base,False,81);prev=1;transfers=[];drain=None
    for off,(h,c)in enumerate(rv):
        need(c-prev in(0,1),'bad resumed transfer delta')
        if c>prev:transfers.append(off)
        prev=c
        if h==0 and drain is None:drain=off
        if drain is not None:need((h,c)==(0,N),'unstable resumed drain')
    need(len(transfers)==N-1 and drain is not None and len(rv)==drain+3,'no complete resumed transfer');claimed=t.get('resume_transfer_phase_offsets_ticks');need(type(claimed)is list and all(integer(v)for v in claimed)and claimed==transfers,'wrong resume offsets');eq(t.get('first_resume_transfer_phase_offset_ticks'),transfers[0],'wrong first resume');eq(t.get('first_drained_phase_offset_ticks'),drain,'wrong drain phase');eq(t.get('first_drained_offset_ticks'),release-base+drain,'wrong global drain offset')
    need(type(t.get('unfreeze_response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?(?:running normally|no longer frozen|unfrozen)\.?',t['unfreeze_response'],re.I)is not None,'missing final unfreeze');ft=frozen(t.get('final_freeze'));need(ft>release+len(rv)-1,'final freeze did not advance');settled(t.get('final'),'MCHEADLESS_POWERED_HOPPER_FINAL',ft)
    return {'frozen_temporal_samples':len(before)+len(locked)+len(resumed)+2,'initial_transfer_offset_ticks':first,'initial_transfer_cooldown':before[-1]['transfer_cooldown'],'powered_start_cooldown':locked[0]['transfer_cooldown'],'powered_cooldown_nonpositive_phase_offset_ticks':expiry,'powered_elapsed_ticks':len(locked)-1,'powered_hold_after_expiry_ticks':2,'resume_transfer_phase_offsets_ticks':transfers,'resume_transfer_cooldowns':[resumed[i]['transfer_cooldown']for i in transfers],'first_resume_transfer_phase_offset_ticks':transfers[0],'first_drained_offset_ticks':release-base+drain,'first_drained_phase_offset_ticks':drain}

def load_bound(path):
    with Path(path).open('rb')as f:b=f.read(512*1024+1)
    need(len(b)<=512*1024,'file exceeds cap')
    def unique(pairs):
        d={}
        for k,v in pairs:need(k not in d,'duplicate JSON key');d[k]=v
        return d
    return json.loads(b,object_pairs_hook=unique,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite JSON'))),hashlib.sha256(b).hexdigest()

def saved_cooldown(proof,be,live,temporal_samples):
    cd=be[0]['transfer_cooldown'];need(integer(cd,-1,80),'bad saved cooldown type');eq(proof.get('transfer_cooldown'),cd,'saved cooldown aggregate mismatch');eq(proof.get('live_frozen_cooldown'),live['transfer_cooldown'],'wrong live cooldown evidence');need(proof.get('saved_cooldown_equal_live')is (cd==live['transfer_cooldown']),'saved/live classification mismatch')
    matches=[s['token']for s in temporal_samples if s['hopper_items']==be[0]['items']and s['chest_items']==be[1]['items']and s['transfer_cooldown']==cd];need(proof.get('matching_temporal_sample_tokens')==matches,'matching prior sample tokens differ');return cd,matches

def verify(report,private_dir):
    need(report.get('status')=='pass'and report.get('scope')=='dedicated_server_no_players_no_rendering'and report.get('fixture')=='powered-hopper-temporal'and report.get('result_scope')=='live_temporal_and_inventories_exact_saved_cooldown_observed_separately'and integer(report.get('schema_version'),1,1),'not a successful actual powered hopper report');j=report.get('jar',{});need(j.get('sha1')==SHA and j.get('version')=='1.21.8'and integer(j.get('size_bytes'),57555044,57555044),'bad official pin');g=report.get('geometry',{});need(all(g.get(k)==v for k,v in {'origin':[0,192,0],'margin_origin':[-16,176,-16],'margin_dimensions':[48]*3,'floors':[list(p)for p in FLOORS],'hopper':list(HP),'hopper_facing':'east','chest':list(CP),'chest_properties':CHEST[1],'power_source':list(SOURCE),'source_block':'minecraft:redstone_block','insert_item':ITEM,'insert_count':N}.items()),'wrong powered geometry')
    runs=report.get('runs');need(type(runs)is list and len(runs)==2,'missing two clean stages');t=runs[0]['timeline'];stats=validate_timeline(t);restart=runs[1].get('restart');settled(restart,'MCHEADLESS_POWERED_HOPPER_RESTART',frozen(runs[1].get('freeze')));all_samples=t['before_power_samples']+t['powered_samples']+t['resume_samples']+[t['final']]
    expected={FLOORS[0]:('minecraft:stone',{}),FLOORS[1]:('minecraft:stone',{}),HP:HOPPER,CP:CHEST};pairs=[];matches_all=[];live_values=[]
    for r,phase,live in zip(runs,('temporal','restart'),(t['final'],restart)):
        need(r.get('phase')==phase and r.get('reported_server_version')=='1.21.8'and r.get('ready')is True and r.get('save_flush')is True and integer(r.get('exit_code'),0,0),'missing clean actual stage');proof=r.get('saved_state',{});name='powered-hopper-private-'+phase+'-x0-y192-z0.json';need(proof.get('phase')==phase and proof.get('snapshot_file')==name,'missing snapshot linkage')
        for k,v in (('target_cells_verified',4096),('margin_block_cells_verified',110592),('non_air',4),('block_entities_verified',2),('hopper_count',0),('chest_count',N)):eq(proof.get(k),v,'wrong saved count')
        s,digest=load_bound(Path(private_dir)/name);need(digest==proof.get('sha256'),'snapshot hash mismatch');need(integer(s.get('schema_version'),1,1)and s.get('origin')==[0,192,0]and s.get('dimensions')==[16]*3 and s.get('order')=='x-fastest,z-next,y-last'and s.get('properties_preserved')is True,'bad section metadata');pal=s.get('palette');ix=s.get('states');need(type(pal)is list and 1<=len(pal)<=4096 and type(ix)is list and len(ix)==4096,'bad section buffers')
        for i,j in enumerate(ix):
            need(integer(j,0,len(pal)-1),'bad palette index');v=expected.get((i%16,192+i//256,(i//16)%16),('minecraft:air',{}));need(pal[j]=={'id':v[0],'properties':v[1]},'closed block mismatch')
        be=s.get('block_entities');need(type(be)is list and len(be)==2,'missing two block entities')
        for e,p,ident,n in zip(be,(HP,CP),(HOPPER[0],CHEST[0]),(0,N)):
            need(type(e)is dict and set(e)=={'id','position','items','transfer_cooldown'}and e.get('id')==ident and e.get('position')==list(p)and items(e.get('items'))==n,'wrong saved inventory');need(e['transfer_cooldown']is None if p==CP else integer(e['transfer_cooldown'],-1,80),'wrong saved cooldown type')
        v,m=saved_cooldown(proof,be,live,all_samples);pairs.append(v);matches_all.append(m);live_values.append(live['transfer_cooldown'])
    exact=pairs==live_values;need(report.get('saved_cooldown_persistence_exact')is exact,'top-level saved cooldown flag mismatch')
    return {'status':'actual_reference_live_timeline_inventory_exact'if exact else 'actual_reference_live_timeline_inventory_exact_saved_cooldown_discrepancy',**stats,'clean_runs':2,'saved_target_cells_verified':8192,'reported_margin_block_cells_verified':221184,'saved_block_entities_verified':4,'chest_stones_persisted':N,'saved_cooldown_persistence_exact':exact,'saved_phase_cooldowns':pairs,'live_final_and_restart_cooldowns':live_values,'matching_temporal_sample_tokens':matches_all}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--report',required=True);p.add_argument('--private-dir',required=True);a=p.parse_args()
    try:r,_=load_bound(a.report);print(json.dumps(verify(r,a.private_dir),sort_keys=True));return 0
    except (ValueError,TypeError,KeyError,OSError)as e:print(json.dumps({'status':'failed','error':str(e)[:200]}));return 1
if __name__=='__main__':raise SystemExit(main())
