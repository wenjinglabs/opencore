#!/usr/bin/env python3
"""Independent validation of falling-sand temporal report and closed snapshots.

Does not simulate gravity, assume spawn/landing ticks, or treat synthetic
protocol reports as real evidence. Outputs aggregate only, no entity IDs/logs.
"""
import argparse,hashlib,json,math,re
from pathlib import Path
SHA='6bce4ef400e4efaa63a13d5e6f6b500be969ef81'
DEC=re.compile(r'[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?\Z')

def need(ok,why):
    if not ok:raise ValueError(why)

def integer(v,lo=0,hi=2**31-1):return type(v)is int and lo<=v<=hi

def equal_int(v,w,why):need(type(v)is int and v==w,why)

def validated_vector(e,name):
    s=e.get(name+'_decimal');v=e.get(name)
    need(type(s)is list and type(v)is list and len(s)==len(v)==3,'bad vector shape')
    out=[]
    for t,n in zip(s,v):
        need(type(t)is str and 1<=len(t)<=64 and DEC.fullmatch(t) is not None,'bad decimal vector')
        x=float(t);need(math.isfinite(x) and abs(x)<=1024 and type(n)in (float,int) and n==x,'invalid vector numeric parity');out.append(x)
    return out

def validate_sample(s,token,tick,initial=False):
    need(type(s)is dict and s.get('token')==token,'sample token mismatch')
    for key in ('game_time','game_time_before','game_time_after'):equal_int(s.get(key),tick,'sample not frozen at expected time')
    need(s.get('floor_verified')is True and s.get('intermediate_air_verified')is True and s.get('support_present')is initial,'sample controls not verified')
    o=s.get('original_sand');l=s.get('landing_sand');c=s.get('entity_count');entity=s.get('entity')
    need(type(o)is bool and type(l)is bool and integer(c,0,1),'invalid observed states');equal_int(s.get('entity_count_rechecked'),c,'entity count not rechecked')
    need(int(o)+int(l)+c==1,'sand conservation differs')
    if c:
        need(type(entity)is dict and set(entity)=={'block_state','position_decimal','motion_decimal','position','motion'} and entity['block_state']=='minecraft:sand','invalid entity state')
        p=validated_vector(entity,'position');m=validated_vector(entity,'motion')
        need(abs(p[0]-8.5)<=1e-12 and abs(p[2]-8.5)<=1e-12 and 200<=p[1]<=206,'entity outside fixed vertical column')
        need(abs(m[0])<=1e-12 and abs(m[2])<=1e-12,'unexpected horizontal motion')
    else:need(entity is None,'entity data present for count zero')
    return o,l,c

def check_step(s,before,after):
    step=s.get('step');need(type(step)is dict and step.get('request')=='tick step 1t','missing one-tick command')
    need(type(step.get('response'))is str and re.fullmatch(r'(?:Stepping(?: the game)?(?: for)?|(?:The )?game is stepping(?: for)?) 1 tick(?:s|\(s\))?\.?',step['response'],re.I) is not None,'bad step response')
    equal_int(step.get('before_game_time'),before,'wrong pre-step time');equal_int(step.get('after_game_time'),after,'wrong post-step time');equal_int(step.get('stable_game_time'),after,'not stably refrozen')

def validate_timeline(t):
    need(type(t)is dict and type(t.get('freeze'))is dict,'missing freeze evidence');freeze=t['freeze'];start=freeze.get('stable_game_time')
    need(integer(start) and type(freeze.get('response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?frozen\.?',freeze['response'],re.I) is not None,'invalid freeze evidence')
    need(validate_sample(t['initial'],'MCHEADLESS_FALL_INITIAL',start,True)==(True,False,0),'initial supported sand not confirmed')
    removal=t.get('support_removal');need(type(removal)is dict and removal.get('response')=='Changed the block at 8, 204, 8','bad support removal');equal_int(removal.get('game_time_before'),start,'wrong removal time');equal_int(removal.get('game_time_after'),start,'removal advanced time')
    setup=t.get('setup');need(type(setup)is dict and type(setup.get('clear_changed_blocks_per_slab'))is list and len(setup['clear_changed_blocks_per_slab'])==6 and all(integer(i,0,18432)for i in setup['clear_changed_blocks_per_slab']),'initial clearing not evidenced')
    samples=t.get('samples');need(type(samples)is list and 4<=len(samples)<=65,'invalid number of temporal samples');spawn=land=None;trajectory=[]
    for offset,s in enumerate(samples):
        equal_int(s.get('offset_ticks'),offset,'missing/duplicate step offset')
        o,l,c=validate_sample(s,'MCHEADLESS_FALL_STEP_'+str(offset),start+offset)
        if offset:check_step(s,start+offset-1,start+offset)
        else:need('step' not in s,'offset 0 incorrectly stepped')
        if o:need(spawn is None and land is None,'original block reappeared')
        elif c:
            if spawn is None:spawn=offset
            need(land is None,'entity reappeared after landing');trajectory.append(s['entity']['position_decimal'][1])
        elif l:
            need(spawn is not None,'no observed entity before landing')
            if land is None:land=offset
    need(spawn is not None and land is not None and land>spawn and len(samples)==land+3 and len(trajectory)==land-spawn,'missing complete landed timeline')
    equal_int(t.get('first_entity_offset_ticks'),spawn,'wrong first entity offset');equal_int(t.get('first_landing_offset_ticks'),land,'wrong first landing offset')
    need(t.get('final_predicate')=={'blocks_verified':True,'entity_count':0} and type(t.get('unfreeze_response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?(?:running normally|no longer frozen|unfrozen)\.?',t['unfreeze_response'],re.I) is not None,'missing final settled evidence')
    return {'frozen_samples':len(samples)+1,'entity_samples':len(trajectory),'first_entity_offset_ticks':spawn,'first_landing_offset_ticks':land,'first_entity_y_decimal':trajectory[0],'last_entity_y_decimal':trajectory[-1]}

def load_bound(path):
    with Path(path).open('rb')as f:data=f.read(512*1024+1)
    need(len(data)<=512*1024,'report or snapshot size exceeds cap')
    def unique(pairs):
        d={}
        for k,v in pairs:
            need(k not in d,'duplicate JSON key');d[k]=v
        return d
    return json.loads(data,object_pairs_hook=unique,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite JSON constant'))),hashlib.sha256(data).hexdigest()

def verify(report,private_dir):
    need(report.get('status')=='pass' and report.get('scope')=='dedicated_server_no_players_no_rendering' and report.get('fixture')=='falling-sand-temporal' and report.get('schema_version')==1,'not successful actual falling-sand report')
    jar=report.get('jar',{});need(jar.get('sha1')==SHA and jar.get('size_bytes')==57555044 and jar.get('version')=='1.21.8','incorrect pinned server provenance')
    g=report.get('geometry',{});need(all(g.get(k)==v for k,v in {'origin':[0,192,0],'margin_origin':[-16,176,-16],'margin_dimensions':[48]*3,'floor':[8,200,8],'landing':[8,201,8],'temporary_support':[8,204,8],'original':[8,205,8]}.items()),'incorrect fixed fixture geometry')
    runs=report.get('runs');need(type(runs)is list and len(runs)==2,'missing two closed runs')
    stats=validate_timeline(runs[0]['timeline']);need(runs[1].get('restart_predicate')=={'blocks_verified':True,'entity_count':0},'missing restart settled predicates')
    for r,phase in zip(runs,('temporal','restart')):
        need(r.get('phase')==phase and r.get('ready')is True and r.get('reported_server_version')=='1.21.8' and r.get('save_flush')is True and type(r.get('exit_code'))is int and r['exit_code']==0,'missing clean stage provenance')
        p=r.get('saved_state',{});name='falling-sand-private-'+phase+'-x0-y192-z0.json'
        need(p.get('phase')==phase and p.get('snapshot_file')==name and p.get('landed_sand')is True,'missing closed snapshot')
        equal_int(p.get('target_cells_verified'),4096,'incomplete target count');equal_int(p.get('margin_block_cells_verified'),110592,'incomplete margin count');equal_int(p.get('non_air'),2,'wrong closed nonair count')
        section,digest=load_bound(Path(private_dir)/name);need(digest==p.get('sha256'),'snapshot digest mismatch')
        need(section.get('schema_version')==1 and section.get('origin')==[0,192,0] and section.get('dimensions')==[16]*3 and section.get('properties_preserved')is True and section.get('order')=='x-fastest,z-next,y-last','snapshot schema mismatch')
        pal=section.get('palette');ix=section.get('states');need(type(pal)is list and 1<=len(pal)<=4096 and type(ix)is list and len(ix)==4096,'snapshot buffer size mismatch')
        for i,j in enumerate(ix):
            need(integer(j,0,len(pal)-1),'invalid block palette index');xyz=(i%16,192+i//256,(i//16)%16)
            want='minecraft:stone' if xyz==(8,200,8) else 'minecraft:sand' if xyz==(8,201,8) else 'minecraft:air'
            need(pal[j]=={'id':want,'properties':{}},'closed target state mismatch')
    return {'status':'actual_reference_exact',**stats,'saved_target_cells_verified':8192,'reported_margin_block_cells_verified':221184,'clean_runs':2}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--report',required=True);p.add_argument('--private-dir',required=True);a=p.parse_args()
    try:r,_=load_bound(a.report);print(json.dumps(verify(r,a.private_dir),sort_keys=True));return 0
    except (ValueError,KeyError,TypeError,OSError)as e:print(json.dumps({'status':'failed','error':str(e)[:200]}));return 1
if __name__=='__main__':raise SystemExit(main())
