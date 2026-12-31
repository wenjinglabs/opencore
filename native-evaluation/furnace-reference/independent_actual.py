"""Independent sampled fixed furnace recurrence and closed storage check."""
import pathlib,json,hashlib,sys
ROOT=pathlib.Path(__file__).resolve().parent.parent
if len(sys.argv)!=3: raise SystemExit('usage: independent_actual.py PRIVATE_REPORT PRIVATE_RUN_DIR')
d=pathlib.Path(sys.argv[2]).resolve(strict=True);r=json.loads(pathlib.Path(sys.argv[1]).read_text())
assert r['status']=='pass' and r['scope']=='dedicated_server_no_players_no_rendering' and r['fixture']=='furnace-temporal' and type(r['schema_version'])is int and r['schema_version']==1
j=r['jar'];assert j['version']=='1.21.8' and j['sha1']=='6bce4ef400e4efaa63a13d5e6f6b500be969ef81' and j['size_bytes']==57555044
assert r['settings']=={'enable-query':'false','enable-rcon':'false','enable-status':'false','enforce-whitelist':'true','online-mode':'true','server-ip':'127.0.0.1','server-port':'0','white-list':'true'}
furnace=(8,201,8);floor=(8,200,8);props={'facing':'north','lit':'false'}
item_ids=['minecraft:cobblestone','minecraft:coal','minecraft:stone']
def items(v):return [{'slot':i,'count':1,'id':item_ids[i]} for i,val in enumerate(v) if val]
assert r['geometry']=={'floor':list(floor),'fuel':items((0,1,0))[0],'furnace':list(furnace),'furnace_facing':'north','input':items((1,0,0))[0],'margin_dimensions':[48]*3,'margin_origin':[-16,176,-16],'origin':[0,192,0],'output':items((0,0,1))[0]}
a,b=r['runs'];assert a['phase']=='temporal' and b['phase']=='restart'
for run in (a,b):assert run['ready'] is True and run['reported_server_version']=='1.21.8' and run['save_flush'] is True and type(run['exit_code'])is int and run['exit_code']==0
t=a['timeline'];start=t['freeze']['stable_game_time'];assert start==90 and t['freeze']['response']=='The game is frozen'
schema={k:{'initial':0,'tag':'short','name':v} for k,v in zip(('cook_spent','cook_total','fuel_remaining','fuel_total'),('cooking_time_spent','cooking_total_time','lit_time_remaining','lit_total_time'))}
assert t['counter_schema']==schema
assert t['insertion']=={'commands':['item replace block 8 201 8 container.0 with minecraft:cobblestone 1','item replace block 8 201 8 container.1 with minecraft:coal 1'],'game_time_before':90,'game_time_after':90,'ordered_barrier_verified':True}
def counters(spent,total,remaining,fuel):return dict(zip(schema,(spent,total,remaining,fuel)))
def check_obs(s,token,tick,v,c,lit):
 assert s['token']=='MCHEADLESS_FURNACE_'+token and all(type(s[k])is int and s[k]==tick for k in ('game_time','game_time_before','game_time_after')) and s['contents_rechecked'] is True and s['controls_verified'] is True and s['lit'] is lit
 assert s['items']==items(v)
 assert all(type(s[k])is int and s[k]==x for k,x in zip(('input_count','fuel_count','output_count'),v))
 assert all(type(i['count'])is int and type(i['slot'])is int for i in s['items'])
 assert s['counters']==c and all(type(x)is int for x in s['counters'].values())
check_obs(t['initial'],'INITIAL',start,(0,0,0),counters(0,0,0,0),False)
offsets=[0,1,65,129,193,198,199,200,201,202]
assert len(t['samples'])==len(offsets)
# Closed-form prediction only for sampled controlled schedule. No assertion of
# exact unobserved burn-out tick or implementation order in official game.
for i,(off,s) in enumerate(zip(offsets,t['samples'])):
 assert type(s['offset_ticks'])is int and s['offset_ticks']==off
 v=(int(off<200),int(off==0),int(off>=200))
 c=counters(off if off<200 else 0,200,1601-off if off else 0,1600 if off else 0)
 check_obs(s,'STEP_'+str(off),start+off,v,c,bool(off))
 if i:
  prev=offsets[i-1];step=off-prev
  assert s['step']=={'after_game_time':start+off,'before_game_time':start+prev,'request':f'tick step {step}t','requested_ticks':step,'response':f'Stepping {step} tick(s)','stable_game_time':start+off}
 else: assert 'step' not in s
 assert v[0]+v[2]==1
assert t['first_ignition_offset_ticks']==1 and t['first_output_offset_ticks']==200
assert t['unfreeze_response']=='The game is running normally' and t['settle_remaining_fuel']['requested_ticks']==1399+20
finalc=counters(0,200,0,1600);finalv=(0,0,1)
assert t['final_freeze']['response']==b['freeze']['response']=='The game is frozen'
assert t['final_freeze']['stable_game_time']>start+202 and b['freeze']['stable_game_time']>t['final_freeze']['stable_game_time']
check_obs(t['final'],'FINAL',t['final_freeze']['stable_game_time'],finalv,finalc,False)
check_obs(b['restart'],'RESTART',b['freeze']['stable_game_time'],finalv,finalc,False)
def expected(p):
 if p==furnace:return {'id':'minecraft:furnace','properties':props}
 return {'id':'minecraft:'+('stone' if p==floor else 'air'),'properties':{}}
expected_be={'id':'minecraft:furnace','position':list(furnace),'items':items(finalv),'counters':finalc}
for run in (a,b):
 p=run['saved_state'];assert p['phase']==run['phase'] and p['target_cells_verified']==4096 and p['margin_block_cells_verified']==110592 and p['non_air']==2 and p['block_entities_verified']==1 and p['items']==items(finalv) and p['counters']==finalc
 f=d/p['snapshot_file'];raw=f.read_bytes();assert hashlib.sha256(raw).hexdigest()==p['sha256'];s=json.loads(raw)
 assert s['origin']==[0,192,0] and s['dimensions']==[16]*3 and s['order']=='x-fastest,z-next,y-last' and s['properties_preserved'] is True and len(s['states'])==4096 and s['block_entities']==[expected_be]
 for i,j in enumerate(s['states']):assert type(j)is int and 0<=j<len(s['palette']) and s['palette'][j]==expected((i%16,192+i//256,(i//16)%16))
sys.path.insert(0,str(ROOT/'mc-headless'))
from anvil_probe import read_region,parse_chunk
from furnace_timing_fixture import read_entities
region=d/'smoke-world/region';n=0;be={}
for cx in range(-1,2):
 for cz in range(-1,2):
  raw=read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz);parts=parse_chunk(raw,cx,cz)
  got=read_entities(raw,cx,cz,schema);assert not(set(be)&set(got));be.update(got)
  for sy in range(11,14):
   p=parts[sy]
   for i in range(4096):assert p.entries[p.index_at(i)]==expected((16*cx+i%16,16*sy+i//256,16*cz+(i//16)%16));n+=1
assert n==110592 and be=={furnace:expected_be}
print('PASS actual 13 bracketed frozen observations (10 timeline samples /9 step requests), sampled recurrence ignition1/completion200, stable output fuel settle/restart; 8192 closed target and final raw margin110592 cells/1 typed furnace BE.')
