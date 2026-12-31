#!/usr/bin/env python3
"""Independent validation of actual hopper temporal report + closed inventories.
No simulation, no assumed cadence. Synthetic reports rejected by actual CLI.
"""
import argparse,hashlib,json,re
from pathlib import Path
SHA='6bce4ef400e4efaa63a13d5e6f6b500be969ef81';N=4;ITEM='minecraft:stone'
HP=(8,201,8);CP=(9,201,8);FLOORS=((8,200,8),(9,200,8))
HOPPER=('minecraft:hopper',{'enabled':'true','facing':'east'});CHEST=('minecraft:chest',{'facing':'north','type':'single','waterlogged':'false'})

def need(ok,why):
    if not ok:raise ValueError(why)
def integer(v,lo=0,hi=2**31-1):return type(v)is int and lo<=v<=hi
def equal_int(v,w,why):need(type(v)is int and v==w,why)

def validate_items(v):
    need(type(v)is list and len(v)<=1,'invalid inventory list')
    if not v:return 0
    s=v[0];need(type(s)is dict and set(s)=={'id','slot','count'} and s['id']==ITEM and integer(s['slot'],0,0) and integer(s['count'],1,N),'invalid known stone stack');return s['count']

def validate_contents(s,total):
    need(type(s)is dict,'invalid inventory sample');h=validate_items(s.get('hopper_items'));c=validate_items(s.get('chest_items'))
    equal_int(s.get('hopper_count'),h,'wrong hopper total');equal_int(s.get('chest_count'),c,'wrong chest total');need(h+c==total and integer(s.get('transfer_cooldown'),-1,80),'inventory conservation or typed cooldown failed');return h,c

def validate_sample(s,token,tick,total):
    need(type(s)is dict and s.get('token')==token and s.get('controls_verified')is True and s.get('contents_rechecked')is True,'missing sample token/control/recheck')
    for k in ('game_time','game_time_before','game_time_after'):equal_int(s.get(k),tick,'sample game clock differs')
    return validate_contents(s,total)

def validate_timeline(t):
    need(type(t)is dict and type(t.get('freeze'))is dict,'missing freeze evidence');f=t['freeze'];start=f.get('stable_game_time')
    need(integer(start) and type(f.get('response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?frozen\.?',f['response'],re.I) is not None,'invalid freeze ack')
    setup=t.get('setup');need(type(setup)is dict and type(setup.get('clear_changed_blocks_per_slab'))is list and len(setup['clear_changed_blocks_per_slab'])==6 and all(integer(i,0,18432)for i in setup['clear_changed_blocks_per_slab']),'bounded clear not established')
    need(validate_sample(t.get('initial'),'MCHEADLESS_HOPPER_INITIAL',start,0)==(0,0),'initial empty inventory not confirmed')
    ins=t.get('insertion');need(type(ins)is dict and ins.get('request')=='item replace block 8 201 8 container.0 with minecraft:stone 4' and ins.get('ordered_barrier_verified')is True,'bad insertion evidence');equal_int(ins.get('game_time_before'),start,'bad insertion start');equal_int(ins.get('game_time_after'),start,'insertion advanced time')
    samples=t.get('samples');need(type(samples)is list and 4<=len(samples)<=81,'bad sample count');offsets=[];previous=0;drained=None
    for offset,s in enumerate(samples):
        h,c=validate_sample(s,'MCHEADLESS_HOPPER_STEP_'+str(offset),start+offset,N);equal_int(s.get('offset_ticks'),offset,'bad offset')
        if offset==0:need(h==N and c==0 and 'step'not in s,'bad post-insert state')
        else:
            step=s.get('step');need(type(step)is dict and step.get('request')=='tick step 1t' and type(step.get('response'))is str and re.fullmatch(r'(?:Stepping(?: the game)?(?: for)?|(?:The )?game is stepping(?: for)?) 1 tick(?:s|\(s\))?\.?',step['response'],re.I) is not None,'missing step ack')
            equal_int(step.get('before_game_time'),start+offset-1,'bad step before time');equal_int(step.get('after_game_time'),start+offset,'bad step after time');equal_int(step.get('stable_game_time'),start+offset,'bad refreeze time')
        need(c-previous in (0,1),'nonmonotonic/multi-item transition')
        if c>previous:offsets.append(offset)
        previous=c
        if h==0:
            if drained is None:drained=offset
        if drained is not None:need(h==0 and c==N,'unstable drained state')
    need(len(offsets)==N and drained is not None and len(samples)==drained+3,'incomplete transfer/drain timeline')
    reported=t.get('observed_transfer_offsets_ticks');need(type(reported)is list and all(integer(v)for v in reported) and reported==offsets,'wrong transfer offsets');equal_int(t.get('first_drained_offset_ticks'),drained,'wrong drain offset')
    final=t.get('final_predicate');need(type(final)is dict and final.get('controls_verified')is True and validate_contents(final,N)==(0,N),'final storage not confirmed')
    need(type(t.get('unfreeze_response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?(?:running normally|no longer frozen|unfrozen)\.?',t['unfreeze_response'],re.I) is not None,'missing unfreeze ack')
    return {'frozen_samples':len(samples)+1,'initial_cooldown':t['initial']['transfer_cooldown'],'post_insert_cooldown':samples[0]['transfer_cooldown'],'transfer_offsets_ticks':offsets,'transfer_intervals_ticks':[b-a for a,b in zip(offsets,offsets[1:])],'first_drained_offset_ticks':drained,'post_transfer_cooldowns':[samples[i]['transfer_cooldown']for i in offsets]}

def load_bound(path):
    with Path(path).open('rb')as f:data=f.read(512*1024+1)
    need(len(data)<=512*1024,'file exceeds cap')
    def unique(pairs):
        d={}
        for k,v in pairs:need(k not in d,'duplicate JSON key');d[k]=v
        return d
    return json.loads(data,object_pairs_hook=unique,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite JSON constant'))),hashlib.sha256(data).hexdigest()

def verify(report,private_dir):
    need(report.get('status')=='pass' and report.get('scope')=='dedicated_server_no_players_no_rendering' and report.get('fixture')=='hopper-chest-temporal' and type(report.get('schema_version'))is int and report['schema_version']==1,'report not actual successful hopper reference')
    jar=report.get('jar',{});need(jar.get('sha1')==SHA and type(jar.get('size_bytes'))is int and jar['size_bytes']==57555044 and jar.get('version')=='1.21.8','incorrect official pin')
    g=report.get('geometry',{});need(all(g.get(k)==v for k,v in {'origin':[0,192,0],'margin_origin':[-16,176,-16],'margin_dimensions':[48]*3,'floors':[list(p)for p in FLOORS],'hopper':list(HP),'hopper_properties':HOPPER[1],'chest':list(CP),'chest_properties':CHEST[1],'insert_item':ITEM,'insert_count':N}.items()),'wrong geometry')
    runs=report.get('runs');need(type(runs)is list and len(runs)==2,'two clean runs required');stats=validate_timeline(runs[0]['timeline']);rp=runs[1].get('restart_predicate');need(type(rp)is dict and rp.get('controls_verified')is True and validate_contents(rp,N)==(0,N),'restart storage not confirmed')
    expected={FLOORS[0]:('minecraft:stone',{}),FLOORS[1]:('minecraft:stone',{}),HP:HOPPER,CP:CHEST}
    for r,phase in zip(runs,('temporal','restart')):
        need(r.get('phase')==phase and r.get('reported_server_version')=='1.21.8' and r.get('ready')is True and r.get('save_flush')is True and integer(r.get('exit_code'),0,0),'missing actual clean run')
        proof=r.get('saved_state',{});name='hopper-private-'+phase+'-x0-y192-z0.json';need(proof.get('phase')==phase and proof.get('snapshot_file')==name,'missing closed snapshot linkage')
        for key,n in (('target_cells_verified',4096),('margin_block_cells_verified',110592),('non_air',4),('block_entities_verified',2),('hopper_count',0),('chest_count',N)):equal_int(proof.get(key),n,'closed count mismatch')
        s,digest=load_bound(Path(private_dir)/name);need(digest==proof.get('sha256'),'saved digest mismatch');need(type(s.get('schema_version'))is int and s['schema_version']==1 and s.get('origin')==[0,192,0] and s.get('dimensions')==[16]*3 and s.get('order')=='x-fastest,z-next,y-last' and s.get('properties_preserved')is True,'bad saved section metadata')
        pal=s.get('palette');ix=s.get('states');need(type(pal)is list and 1<=len(pal)<=4096 and type(ix)is list and len(ix)==4096,'bad saved section buffers')
        for i,j in enumerate(ix):
            need(integer(j,0,len(pal)-1),'invalid palette index');p=(i%16,192+i//256,(i//16)%16);v=expected.get(p,('minecraft:air',{}));need(pal[j]=={'id':v[0],'properties':v[1]},'closed block mismatch')
        bes=s.get('block_entities');need(type(bes)is list and len(bes)==2,'missing actual saved storage');h,c=bes
        for b,p,ident,n in ((h,HP,HOPPER[0],0),(c,CP,CHEST[0],N)):
            need(type(b)is dict and set(b)=={'id','position','items','transfer_cooldown'} and b['id']==ident and b['position']==list(p) and validate_items(b['items'])==n,'wrong closed inventory')
        need(integer(h['transfer_cooldown'],-1,80) and integer(proof.get('transfer_cooldown'),-1,80) and h['transfer_cooldown']==proof['transfer_cooldown'] and c['transfer_cooldown']is None,'wrong closed typed cooldown')
    return {'status':'actual_reference_exact',**stats,'clean_runs':2,'saved_target_cells_verified':8192,'reported_margin_block_cells_verified':221184,'saved_block_entities_verified':4,'chest_items_preserved':N}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--report',required=True);p.add_argument('--private-dir',required=True);a=p.parse_args()
    try:r,_=load_bound(a.report);print(json.dumps(verify(r,a.private_dir),sort_keys=True));return 0
    except (ValueError,KeyError,TypeError,OSError)as e:print(json.dumps({'status':'failed','error':str(e)[:200]}));return 1
if __name__=='__main__':raise SystemExit(main())
