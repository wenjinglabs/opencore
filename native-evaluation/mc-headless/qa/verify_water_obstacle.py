#!/usr/bin/env python3
"""Independent actual water obstacle fixture verifier. No level model or BFS.
Checks strict per-phase levels, observed persistence, complete saved target
state and margin/count/hash linkage. The measured grid is the reference.
"""
import argparse,hashlib,json
from pathlib import Path
SHA='6bce4ef400e4efaa63a13d5e6f6b500be969ef81';ORIGIN=(0,192,0);SOURCE=(2,201,8);BLOCKER=(5,201,8);AIR='minecraft:air';STONE='minecraft:stone';WATER='minecraft:water';PHASES=('blocked','open','removed','restart_removed')
FLOORS={(x,200,z)for z in range(6,11)for x in range(1,12)};TOP={(x,201,z)for z in range(6,11)for x in range(1,12)};CHANNEL=tuple((x,201,8)for x in range(2,11))+tuple((x,201,z)for z in(7,9)for x in range(4,7));PERMANENT=FLOORS|(TOP-set(CHANNEL))

def need(ok,why):
    if not ok:raise ValueError(why)
def integer(v,lo=0,hi=2**31-1):return type(v)is int and lo<=v<=hi
def eq(v,w,why):need(type(v)is int and v==w,why)

def check_levels(v,phase):
    need(type(v)is list and len(v)==15 and phase in PHASES,'invalid observed level vector');active=phase in('blocked','open')
    for p,l in zip(CHANNEL,v):
        need(l is None or l=='stone'or integer(l,0,7),'invalid typed level or falling flow')
        if p==BLOCKER and phase=='blocked':need(l=='stone','missing blocked center stone')
        else:need(l!='stone','unexpected channel stone')
        if active and p==SOURCE:need(integer(l,0,0),'missing active source')
        elif active:need(not integer(l,0,0),'regenerated source')
        else:need(l is None,'not fully drained')
    return v

def validate_observations(report):
    g=report.get('geometry',{});need(all(g.get(k)==v for k,v in {'origin':[0,192,0],'margin_origin':[-16,176,-16],'margin_dimensions':[48]*3,'floor_rectangle':[1,200,6,11,200,10],'top_rectangle':[1,201,6,11,201,10],'channel_positions':[list(p)for p in CHANNEL],'source':list(SOURCE),'blocker':list(BLOCKER),'permanent_stone_count':95,'settle_ticks':240}.items()),'bad exact geometry');runs=report.get('runs');need(type(runs)is list and len(runs)==4,'missing closed phase sequence');previous=None;levels=[]
    for r,phase in zip(runs,PHASES):
        need(type(r)is dict and r.get('phase')==phase and r.get('reported_server_version')=='1.21.8'and r.get('ready')is True and r.get('save_flush')is True and integer(r.get('exit_code'),0,0),'not clean verified phase');need(type(r.get('settle'))is dict and integer(r['settle'].get('requested_ticks'),240,240),'missing fixed settle request')
        if phase=='blocked':
            s=r.get('setup');need(type(s)is dict and type(s.get('clear_changed_blocks_per_slab'))is list and len(s['clear_changed_blocks_per_slab'])==6 and all(integer(i,0,18432)for i in s['clear_changed_blocks_per_slab']),'missing fixed clear evidence');eq(s.get('floor_blocks_placed'),55,'wrong floor count');eq(s.get('top_blocks_placed'),55,'wrong top count');eq(s.get('channel_open_cells'),14,'wrong initial opening count')
        else:
            need(r.get('preceding_state_verified')is True and check_levels(r.get('preceding_live_levels'),PHASES[len(levels)-1])==previous,'previous saved phase live state mismatch')
        v=check_levels(r.get('live_levels'),phase);levels.append(v);previous=v
    return levels

def load_bound(path):
    with Path(path).open('rb')as f:b=f.read(512*1024+1)
    need(len(b)<=512*1024,'file exceeds bound')
    def unique(pairs):
        d={}
        for k,v in pairs:need(k not in d,'duplicate JSON key');d[k]=v
        return d
    return json.loads(b,object_pairs_hook=unique,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite JSON'))),hashlib.sha256(b).hexdigest()

def expected(p,levels):
    if p in PERMANENT:return {'id':STONE,'properties':{}}
    if p in CHANNEL:
        v=levels[CHANNEL.index(p)]
        if v=='stone':return {'id':STONE,'properties':{}}
        if type(v)is int:return {'id':WATER,'properties':{'level':str(v)}}
    return {'id':AIR,'properties':{}}

def verify(report,private_dir):
    need(report.get('status')=='pass'and report.get('scope')=='dedicated_server_no_players_no_rendering'and report.get('fixture')=='water-obstacle-branch'and report.get('result_scope')=='observed_water_levels_only_no_shortest_path_assumption'and integer(report.get('schema_version'),1,1),'not actual observed-water reference');jar=report.get('jar',{});need(jar.get('sha1')==SHA and jar.get('version')=='1.21.8'and integer(jar.get('size_bytes'),57555044,57555044),'bad official pin');levels=validate_observations(report)
    for r,phase,v in zip(report['runs'],PHASES,levels):
        p=r.get('saved_state',{});name='water-obstacle-private-'+phase+'-x0-y192-z0.json';need(p.get('phase')==phase and p.get('snapshot_file')==name and p.get('live_saved_exact')is True and check_levels(p.get('observed_levels'),phase)==v,'bad saved/live linkage');count=sum(type(x)is int and x>0 for x in v);sources=sum(type(x)is int and x==0 for x in v)
        for k,n in (('target_cells_verified',4096),('margin_block_cells_verified',110592),('stone_count',95+int(phase=='blocked')),('source_cells',sources),('flowing_cells',count),('falling_levels',0)):eq(p.get(k),n,'wrong saved aggregate count')
        s,digest=load_bound(Path(private_dir)/name);need(digest==p.get('sha256'),'snapshot hash mismatch');need(integer(s.get('schema_version'),1,1)and s.get('origin')==list(ORIGIN)and s.get('dimensions')==[16]*3 and s.get('order')=='x-fastest,z-next,y-last'and s.get('properties_preserved')is True,'bad saved section metadata');pal=s.get('palette');ix=s.get('states');need(type(pal)is list and 1<=len(pal)<=4096 and type(ix)is list and len(ix)==4096,'bad section buffers')
        for i,j in enumerate(ix):
            need(integer(j,0,len(pal)-1),'bad palette index');p=(i%16,192+i//256,(i//16)%16);need(pal[j]==expected(p,v),'closed actual observed state mismatch')
    return {'status':'actual_reference_observed_exact','clean_runs':4,'per_phase_levels':dict(zip(PHASES,levels)),'source_cells':[sum(type(x)is int and x==0 for x in v)for v in levels],'flowing_cells':[sum(type(x)is int and x>0 for x in v)for v in levels],'live_saved_target_cells_verified':16384,'reported_margin_block_cells_verified':442368,'shortest_path_assumed':False}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--report',required=True);p.add_argument('--private-dir',required=True);a=p.parse_args()
    try:r,_=load_bound(a.report);print(json.dumps(verify(r,a.private_dir),sort_keys=True));return 0
    except (ValueError,KeyError,TypeError,OSError)as e:print(json.dumps({'status':'failed','error':str(e)[:200]}));return 1
if __name__=='__main__':raise SystemExit(main())
