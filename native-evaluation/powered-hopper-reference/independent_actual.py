"""Independent powered hopper actual sampled recurrence and closed proof."""
import pathlib,json,hashlib,sys
ROOT=pathlib.Path(__file__).resolve().parent.parent
if len(sys.argv)!=3: raise SystemExit('usage: independent_actual.py PRIVATE_REPORT PRIVATE_RUN_DIR')
d=pathlib.Path(sys.argv[2]).resolve(strict=True);r=json.loads(pathlib.Path(sys.argv[1]).read_text())
assert r['status']=='pass' and r['scope']=='dedicated_server_no_players_no_rendering' and r['fixture']=='powered-hopper-temporal' and r['saved_cooldown_persistence_exact'] is True
j=r['jar'];assert j['version']=='1.21.8' and j['sha1']=='6bce4ef400e4efaa63a13d5e6f6b500be969ef81' and j['sha256']=='2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7' and j['size_bytes']==57555044
assert r['settings']=={'enable-query':'false','enable-rcon':'false','enable-status':'false','enforce-whitelist':'true','online-mode':'true','server-ip':'127.0.0.1','server-port':'0','white-list':'true'}
H=(8,201,8);C=(9,201,8);floor={(x,200,8) for x in (8,9)};P=(7,201,8);hp={'facing':'east','enabled':'true'};cp={'facing':'north','type':'single','waterlogged':'false'}
assert r['geometry']=={'chest':list(C),'chest_properties':cp,'floors':[list(x) for x in sorted(floor)],'hopper':list(H),'hopper_facing':'east','insert_count':4,'insert_item':'minecraft:stone','margin_dimensions':[48]*3,'margin_origin':[-16,176,-16],'origin':[0,192,0],'power_source':list(P),'source_block':'minecraft:redstone_block'}
a,b=r['runs'];assert a['phase']=='temporal' and b['phase']=='restart'
for run in (a,b):assert run['ready'] is True and run['reported_server_version']=='1.21.8' and run['save_flush'] is True and type(run['exit_code'])is int and run['exit_code']==0
t=a['timeline'];start=t['freeze']['stable_game_time'];assert start==91 and t['freeze']['response']=='The game is frozen'
assert t['insertion']=={'game_time_after':start,'game_time_before':start,'ordered_barrier_verified':True,'request':'item replace block 8 201 8 container.0 with minecraft:stone 4'}
def items(n):return [{'count':n,'id':'minecraft:stone','slot':0}] if n else []
def obs(s,token,tick,h,c,cd,powered):
 assert s['token']=='MCHEADLESS_POWERED_HOPPER_'+token and all(type(s[k])is int and s[k]==tick for k in ('game_time','game_time_before','game_time_after')) and s['contents_rechecked'] is True and s['controls_verified'] is True and s['source_present'] is powered and s['hopper_enabled'] is (not powered)
 for k,v in zip(('hopper','chest'),(h,c)):
  assert type(s[k+'_count'])is int and s[k+'_count']==v and s[k+'_items']==items(v)
  assert all(type(j['count'])is int and type(j['slot'])is int for j in s[k+'_items'])
 assert type(s['transfer_cooldown'])is int and s['transfer_cooldown']==cd
obs(t['initial'],'INITIAL',start,0,0,0,False)
h,c,cd=4,0,0;resume=[];steps=0
for phase,key,offset,n,powered in [('BEFORE','before_power_samples',0,2,False),('LOCKED','powered_samples',1,11,True),('RESUME','resume_samples',11,20,False)]:
 rows=t[key];assert len(rows)==n
 if phase!='BEFORE':
  assert t['power_on' if powered else 'power_off']=={'game_time_after':start+offset,'game_time_before':start+offset,'response':'Changed the block at 7, 201, 8','source_present':powered}
 for i,s in enumerate(rows):
  tick=start+offset+i
  if i:
   cd=max(cd-1,0)
   if h and not powered and cd==0:
    h-=1;c+=1;cd=8
    if phase=='RESUME':resume.append(i)
   assert s['step']=={'after_game_time':tick,'before_game_time':tick-1,'request':'tick step 1t','response':'Stepping 1 tick(s)','stable_game_time':tick};steps+=1
  else:assert 'step' not in s
  assert s['offset_ticks']==offset+i and s['phase_offset_ticks']==i and h+c==4
  obs(s,phase+'_'+str(i),tick,h,c,cd,powered)
assert steps==30 and resume==t['resume_transfer_phase_offsets_ticks']==[1,9,17] and t['first_drained_offset_ticks']==28 and t['first_drained_phase_offset_ticks']==17 and t['first_powered_cooldown_nonpositive_phase_offset_ticks']==8 and t['powered_hold_after_expiry_ticks']==2 and t['initial_transfer_offset_ticks']==1
assert t['unfreeze_response']=='The game is running normally' and t['post_unfreeze_settle']['requested_ticks']==20
obs(t['final'],'FINAL',143,0,4,0,False);obs(b['restart'],'RESTART',165,0,4,0,False)
def expected(p):
 if p==H:return {'id':'minecraft:hopper','properties':hp}
 if p==C:return {'id':'minecraft:chest','properties':cp}
 return {'id':'minecraft:'+('stone' if p in floor else 'air'),'properties':{}}
expected_be=[{'id':'minecraft:'+('chest' if p==C else 'hopper'),'items':items(4 if p==C else 0),'position':list(p),'transfer_cooldown':cd} for p,cd in ((H,0),(C,None))]
for run in (a,b):
 p=run['saved_state'];assert p['phase']==run['phase'] and p['target_cells_verified']==4096 and p['margin_block_cells_verified']==110592 and p['non_air']==4 and p['block_entities_verified']==2 and p['hopper_count']==0 and p['chest_count']==4 and p['live_frozen_cooldown']==p['transfer_cooldown']==0 and p['saved_cooldown_equal_live'] is True and p['matching_temporal_sample_tokens']==['MCHEADLESS_POWERED_HOPPER_FINAL']
 raw=(d/p['snapshot_file']).read_bytes();assert hashlib.sha256(raw).hexdigest()==p['sha256'];s=json.loads(raw)
 assert s['origin']==[0,192,0] and s['dimensions']==[16]*3 and s['properties_preserved'] is True and len(s['states'])==4096 and s['block_entities']==expected_be
 for i,j in enumerate(s['states']):assert type(j)is int and 0<=j<len(s['palette']) and s['palette'][j]==expected((i%16,192+i//256,(i//16)%16))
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
assert n==110592 and set(be)=={H,C} and [be[H],be[C]]==expected_be
print('PASS 36 actual bracketed observations incl restart, 30 exact steps, same-tick power on/off, held10 ticks incl cooldown expiry8 +2; resume1/9/17 and drain28. 8192 saved cells and 4 BE, final raw110592/2 BE, both saved/live0 for this run only.')
