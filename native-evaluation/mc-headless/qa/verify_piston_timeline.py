#!/usr/bin/env python3
"""Independent actual piston timeline/pushed block/closed state verifier.
Exact block state samples, typed moving BE only when verified, no unobserved
within-tick order or hardcoded phase durations. Partial BE is nonzero.
"""
import argparse,hashlib,json,math,re
from pathlib import Path
SHA='6bce4ef400e4efaa63a13d5e6f6b500be969ef81';BASE=(8,201,8);FRONT=(9,201,8);TARGET=(10,201,8);SOURCE=(7,201,8);ROLES={'base':BASE,'front':FRONT,'target':TARGET}
STATES={'air':('minecraft:air',{}),'stone':('minecraft:stone',{}),'piston_retracted':('minecraft:piston',{'extended':'false','facing':'east'}),'piston_extended':('minecraft:piston',{'extended':'true','facing':'east'}),'moving':('minecraft:moving_piston',{'facing':'east','type':'normal'}),'head_full':('minecraft:piston_head',{'facing':'east','short':'false','type':'normal'}),'head_short':('minecraft:piston_head',{'facing':'east','short':'true','type':'normal'})}
DEC=re.compile(r'[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?\Z')

def need(ok,why):
    if not ok:raise ValueError(why)
def integer(v,lo=0,hi=2**31-1):return type(v)is int and lo<=v<=hi
def eq(v,w,why):need(type(v)is int and v==w,why)

def frozen(f):need(type(f)is dict and integer(f.get('stable_game_time'))and type(f.get('response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?frozen\.?',f['response'],re.I)is not None,'missing freeze evidence');return f['stable_game_time']

def validate_be(v,p):
    need(type(v)is dict,'moving BE status missing')
    if v.get('status')=='unverified':need(set(v)=={'status','reason'}and type(v['reason'])is str and 1<=len(v['reason'])<=160,'bad unverified BE status');return False
    need(v.get('status')=='typed_verified'and v.get('contents_rechecked')is True and set(v)=={'status','contents_rechecked','data'},'bad typed moving BE evidence');d=v.get('data')
    fields={'id','position','facing','facing_tag','extending','source','boolean_tag','progress_decimal','progress_tag','progress','moved_state'}
    need(type(d)is dict and set(d)==fields and d['id']=='minecraft:piston'and d['position']==list(p)and integer(d['facing'],0,5)and d['facing_tag']=='byte'and type(d['extending'])is bool and type(d['source'])is bool and d['boolean_tag']=='byte'and d['progress_tag']=='float','bad moving BE typed identity');s=d['progress_decimal'];need(type(s)is str and len(s)<=64 and DEC.fullmatch(s)is not None,'bad moving progress decimal');x=float(s);need(math.isfinite(x)and 0<=x<=1 and type(d['progress'])in(float,int)and d['progress']==x,'bad moving progress numeric parity');m=d['moved_state'];need(type(m)is dict and set(m)=={'id','properties'}and (m['id'],m['properties'])in[v for k,v in STATES.items()if k!='moving'],'unsupported moved state exact properties');return True

def sample(s,token,tick,on):
    need(type(s)is dict and s.get('token')==token and s.get('source_on')is on and s.get('source_predicate_verified')is True,'missing piston source predicate/sample')
    for k in ('game_time','game_time_before','game_time_after'):eq(s.get(k),tick,'piston sample clock mismatch')
    pos=s.get('positions');need(type(pos)is dict and set(pos)==set(ROLES),'missing sample positions');codes=[];total=typed=0
    for role,p in ROLES.items():
        v=pos[role];need(type(v)is dict and set(v)=={'position','state','moving_be'}and v['position']==list(p)and v['state']in STATES,'bad sampled exact position state');codes.append(v['state'])
        if v['state']=='moving':total+=1;typed+=int(validate_be(v['moving_be'],p))
        else:need(v['moving_be']is None,'moving BE present on nonmoving block')
    return tuple(codes),total,typed

def check_step(s,before,after):
    st=s.get('step');need(type(st)is dict and st.get('request')=='tick step 1t'and type(st.get('response'))is str and re.fullmatch(r'(?:Stepping(?: the game)?(?: for)?|(?:The )?game is stepping(?: for)?) 1 tick(?:s|\(s\))?\.?',st['response'],re.I)is not None,'missing exact step evidence');eq(st.get('before_game_time'),before,'wrong before tick');eq(st.get('after_game_time'),after,'wrong after tick');eq(st.get('stable_game_time'),after,'wrong refreeze time')

def toggle(v,tick,on):need(type(v)is dict and v.get('source_on')is on and v.get('response')=='Changed the block at 7, 201, 8','missing piston source mutation');eq(v.get('game_time_before'),tick,'wrong mutation before time');eq(v.get('game_time_after'),tick,'mutation advanced game time')

def phase(samples,prefix,on,start,base,wants):
    need(type(samples)is list and 3<=len(samples)<=21,'bad phase sample count');settled=None;moving=[];total=typed=0;rows=[]
    for off,s in enumerate(samples):
        c,n,k=sample(s,'MCHEADLESS_PISTON_'+prefix+'_'+str(off),start+off,on);eq(s.get('phase_offset_ticks'),off,'wrong phase offset');eq(s.get('offset_ticks'),start+off-base,'wrong global offset');rows.append(list(c));total+=n;typed+=k
        if off:check_step(s,start+off-1,start+off)
        else:need('step'not in s,'phase offset0 stepped unexpectedly')
        if 'moving'in c:moving.append(off)
        if settled is None and c==wants:settled=off
        if settled is not None:need(c==wants,'settled piston state not stable')
    need(settled is not None and len(samples)==settled+3 and bool(moving),'incomplete transition/moving-state evidence')
    return settled,moving,total,typed,rows

def validate_timeline(t):
    need(type(t)is dict,'missing piston timeline');base=frozen(t.get('freeze'));setup=t.get('setup');need(type(setup)is dict and type(setup.get('clear_changed_blocks_per_slab'))is list and len(setup['clear_changed_blocks_per_slab'])==6 and all(integer(i,0,18432)for i in setup['clear_changed_blocks_per_slab']),'missing clear evidence');need(sample(t.get('initial'),'MCHEADLESS_PISTON_INITIAL',base,False)==(('piston_retracted','stone','air'),0,0),'initial state mismatch');toggle(t.get('power_on'),base,True)
    ext=t.get('extension_samples');e,em,et,ek,er=phase(ext,'EXTEND',True,base,base,('piston_extended','head_full','stone'));eq(t.get('first_extended_settled_phase_offset_ticks'),e,'wrong extension settled offset');need(type(t.get('extension_moving_phase_offsets_ticks'))is list and all(integer(i)for i in t['extension_moving_phase_offsets_ticks'])and t['extension_moving_phase_offsets_ticks']==em,'wrong ext moving offsets');release=base+len(ext)-1;toggle(t.get('power_off'),release,False)
    ret=t.get('retraction_samples');r,rm,rt,rk,rr=phase(ret,'RETRACT',False,release,base,('piston_retracted','air','stone'));eq(t.get('first_retracted_settled_phase_offset_ticks'),r,'wrong retraction settled offset');need(type(t.get('retraction_moving_phase_offsets_ticks'))is list and all(integer(i)for i in t['retraction_moving_phase_offsets_ticks'])and t['retraction_moving_phase_offsets_ticks']==rm,'wrong ret moving offsets');eq(t.get('moving_be_samples'),et+rt,'moving BE sample count mismatch');eq(t.get('moving_be_typed_verified_samples'),ek+rk,'typed BE sample count mismatch');need(t.get('moving_be_complete')is (et+rt==ek+rk),'moving BE completeness mismatch')
    need(type(t.get('unfreeze_response'))is str and re.fullmatch(r'(?:The )?game is (?:now )?(?:running normally|no longer frozen|unfrozen)\.?',t['unfreeze_response'],re.I)is not None,'missing unfreeze');final_tick=frozen(t.get('final_freeze'));need(final_tick>release+len(ret)-1,'final freeze did not advance');need(sample(t.get('final'),'MCHEADLESS_PISTON_FINAL',final_tick,False)==(('piston_retracted','air','stone'),0,0),'final piston state mismatch')
    return {'frozen_temporal_samples':len(ext)+len(ret)+2,'first_extended_settled_phase_offset_ticks':e,'first_retracted_settled_phase_offset_ticks':r,'extension_moving_phase_offsets_ticks':em,'retraction_moving_phase_offsets_ticks':rm,'extension_states':er,'retraction_states':rr,'moving_be_samples':et+rt,'moving_be_typed_verified_samples':ek+rk,'moving_be_complete':et+rt==ek+rk}

def load_bound(path):
    with Path(path).open('rb')as f:b=f.read(512*1024+1)
    need(len(b)<=512*1024,'file cap exceeded')
    def unique(pairs):
        d={}
        for k,v in pairs:need(k not in d,'duplicate JSON key');d[k]=v
        return d
    return json.loads(b,object_pairs_hook=unique,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite JSON'))),hashlib.sha256(b).hexdigest()

def verify(report,private_dir):
    need(report.get('status')in('pass','partial_moving_be')and report.get('scope')=='dedicated_server_no_players_no_rendering'and report.get('fixture')=='ordinary-piston-temporal'and integer(report.get('schema_version'),1,1),'not actual piston reference');j=report.get('jar',{});need(j.get('sha1')==SHA and j.get('version')=='1.21.8'and integer(j.get('size_bytes'),57555044,57555044),'bad official pin');g=report.get('geometry',{});need(all(g.get(k)==v for k,v in {'origin':[0,192,0],'margin_origin':[-16,176,-16],'margin_dimensions':[48]*3,'base':list(BASE),'front':list(FRONT),'target':list(TARGET),'power_source':list(SOURCE),'piston_facing':'east','piston_type':'ordinary','pushed_block':'minecraft:stone','power_block':'minecraft:redstone_block'}.items()),'wrong piston geometry')
    runs=report.get('runs');need(type(runs)is list and len(runs)==2,'missing actual clean phases');stats=validate_timeline(runs[0]['timeline']);need(report.get('moving_be_complete')is stats['moving_be_complete']and (report['status']=='pass')is stats['moving_be_complete'],'top-level typed BE classification mismatch');need(sample(runs[1].get('restart'),'MCHEADLESS_PISTON_RESTART',frozen(runs[1].get('freeze')),False)==(('piston_retracted','air','stone'),0,0),'restart state not exact')
    expected={BASE:STATES['piston_retracted'],TARGET:STATES['stone']}
    for r,phase in zip(runs,('temporal','restart')):
        need(r.get('phase')==phase and r.get('reported_server_version')=='1.21.8'and r.get('ready')is True and r.get('save_flush')is True and integer(r.get('exit_code'),0,0),'missing clean save/stop');proof=r.get('saved_state',{});name='piston-private-'+phase+'-x0-y192-z0.json';need(proof.get('phase')==phase and proof.get('snapshot_file')==name and proof.get('margin_block_entities_verified_empty')is True,'missing empty margin BE proof')
        for k,v in (('target_cells_verified',4096),('margin_block_cells_verified',110592),('non_air',2)):eq(proof.get(k),v,'wrong saved proof count')
        sec,digest=load_bound(Path(private_dir)/name);need(digest==proof.get('sha256'),'snapshot digest mismatch');need(integer(sec.get('schema_version'),1,1)and sec.get('origin')==[0,192,0]and sec.get('dimensions')==[16]*3 and sec.get('order')=='x-fastest,z-next,y-last'and sec.get('properties_preserved')is True and sec.get('block_entities')==[],'bad saved section metadata');pal=sec.get('palette');ix=sec.get('states');need(type(pal)is list and 1<=len(pal)<=4096 and type(ix)is list and len(ix)==4096,'bad section buffers')
        for i,j in enumerate(ix):
            need(integer(j,0,len(pal)-1),'bad palette index');want=expected.get((i%16,192+i//256,(i//16)%16),STATES['air']);need(pal[j]=={'id':want[0],'properties':want[1]},'closed block mismatch')
    return {'status':'actual_reference_exact'if stats['moving_be_complete']else 'actual_reference_block_states_exact_moving_be_partial',**stats,'clean_runs':2,'saved_target_cells_verified':8192,'reported_margin_block_cells_verified':221184,'closed_margin_block_entities_empty':True,'stone_pushed_not_pulled':True}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--report',required=True);p.add_argument('--private-dir',required=True);a=p.parse_args()
    try:r,_=load_bound(a.report);v=verify(r,a.private_dir);print(json.dumps(v,sort_keys=True));return 0 if v['moving_be_complete']else 1
    except (ValueError,KeyError,TypeError,OSError)as e:print(json.dumps({'status':'failed','error':str(e)[:200]}));return 1
if __name__=='__main__':raise SystemExit(main())
