"""Independent actual controlled hopper/chest timing and closed inventory proof."""
import pathlib,json,hashlib,sys
ROOT=pathlib.Path(__file__).resolve().parent.parent
if len(sys.argv)!=3: raise SystemExit('usage: independent_actual.py PRIVATE_REPORT PRIVATE_RUN_DIR')
d=pathlib.Path(sys.argv[2]).resolve(strict=True);r=json.loads(pathlib.Path(sys.argv[1]).read_text())
assert r['status']=='pass' and r['scope']=='dedicated_server_no_players_no_rendering' and r['fixture']=='hopper-chest-temporal' and type(r['schema_version'])is int and r['schema_version']==1
j=r['jar'];assert j['version']=='1.21.8' and j['sha1']=='6bce4ef400e4efaa63a13d5e6f6b500be969ef81' and j['size_bytes']==57555044
hopper=(8,201,8);chest=(9,201,8);floor={(8,200,8),(9,200,8)}
hp={'enabled':'true','facing':'east'};cp={'facing':'north','type':'single','waterlogged':'false'}
assert r['geometry']=={'chest':list(chest),'chest_properties':cp,'floors':[list(p) for p in sorted(floor)],'hopper':list(hopper),'hopper_properties':hp,'insert_count':4,'insert_item':'minecraft:stone','margin_dimensions':[48]*3,'margin_origin':[-16,176,-16],'origin':[0,192,0]}
a,b=r['runs'];assert a['phase']=='temporal' and b['phase']=='restart'
for run in (a,b):assert run['ready'] is True and run['reported_server_version']=='1.21.8' and run['save_flush'] is True and type(run['exit_code'])is int and run['exit_code']==0
t=a['timeline'];start=t['freeze']['stable_game_time'];assert start==90 and t['freeze']['response']=='The game is frozen'
assert t['insertion']=={'game_time_after':90,'game_time_before':90,'ordered_barrier_verified':True,'request':'item replace block 8 201 8 container.0 with minecraft:stone 4'}
def items(n):return [{'count':n,'id':'minecraft:stone','slot':0}] if n else []
def state(s,h,c,cd):
 assert type(s['hopper_count'])is int and s['hopper_count']==h and type(s['chest_count'])is int and s['chest_count']==c
 assert s['hopper_items']==items(h) and s['chest_items']==items(c)
 assert type(s['transfer_cooldown'])is int and s['transfer_cooldown']==cd and s['controls_verified'] is True
 for item_list in (s['hopper_items'],s['chest_items']):
  for v in item_list:assert set(v)=={'count','slot','id'} and type(v['count'])is int and type(v['slot'])is int and v['slot']==0
def sample(s,i,h,c,cd,initial=False):
 assert all(type(s[k])is int and s[k]==start+i for k in ('game_time','game_time_before','game_time_after')) and s['contents_rechecked'] is True
 assert s['token']==('MCHEADLESS_HOPPER_INITIAL' if initial else f'MCHEADLESS_HOPPER_STEP_{i}')
 if i:assert s['step']=={'request':'tick step 1t','response':'Stepping 1 tick(s)','before_game_time':start+i-1,'after_game_time':start+i,'stable_game_time':start+i}
 else:assert 'step' not in s
 state(s,h,c,cd)
sample(t['initial'],0,0,0,0,True)
h=4;c=0;cd=0;changes=[]
assert len(t['samples'])==28
for i,s in enumerate(t['samples']):
 if i:
  cd=max(cd-1,0)
  if h and cd==0:h-=1;c+=1;cd=8;changes.append(i)
 sample(s,i,h,c,cd);assert h+c==4
assert changes==[1,9,17,25] and t['observed_transfer_offsets_ticks']==changes and t['first_drained_offset_ticks']==25
state(t['final_predicate'],0,4,0);state(b['restart_predicate'],0,4,0)
assert t['unfreeze_response']=='The game is running normally'
def expected(p):
 if p==hopper:return {'id':'minecraft:hopper','properties':hp}
 if p==chest:return {'id':'minecraft:chest','properties':cp}
 return {'id':'minecraft:'+('stone' if p in floor else 'air'),'properties':{}}
expected_be=[{'id':'minecraft:hopper','items':[],'position':list(hopper),'transfer_cooldown':0},{'id':'minecraft:chest','items':items(4),'position':list(chest),'transfer_cooldown':None}]
for run in (a,b):
 p=run['saved_state'];assert p['phase']==run['phase'] and p['target_cells_verified']==4096 and p['margin_block_cells_verified']==110592 and p['non_air']==4 and p['block_entities_verified']==2 and p['hopper_count']==0 and p['chest_count']==4 and p['transfer_cooldown']==0
 f=d/p['snapshot_file'];raw=f.read_bytes();assert hashlib.sha256(raw).hexdigest()==p['sha256'];s=json.loads(raw)
 assert s['origin']==[0,192,0] and s['dimensions']==[16]*3 and s['properties_preserved'] is True and len(s['states'])==4096 and s['block_entities']==expected_be
 for i,j in enumerate(s['states']):assert s['palette'][j]==expected((i%16,192+i//256,(i//16)%16))
sys.path.insert(0,str(ROOT/'mc-headless'))
from anvil_probe import read_region,parse_chunk
from hopper_timing_fixture import read_block_entities
region=d/'smoke-world/region';n=0;be={}
for cx in range(-1,2):
 for cz in range(-1,2):
  raw=read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz);parts=parse_chunk(raw,cx,cz)
  got=read_block_entities(raw,cx,cz);assert not(set(be)&set(got));be.update(got)
  for sy in range(11,14):
   p=parts[sy]
   for i in range(4096):assert p.entries[p.index_at(i)]==expected((16*cx+i%16,16*sy+i//256,16*cz+(i//16)%16));n+=1
assert n==110592 and set(be)=={hopper,chest} and [be[hopper],be[chest]]==expected_be
print('PASS actual 29 frozen bracket samples, 27 exact steps, conservation & exact cooldown recurrence; transfer1/9/17/25, final/restart explicit empty hopper+stone4 chest/CD0, 8192 closed target and final raw margin110592 cells/2 exact typed BE')
