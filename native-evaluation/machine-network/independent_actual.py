"""Independent actual chain timeline, closed inventory and separate saved cooldown proof."""
import pathlib,json,hashlib,sys
ROOT=pathlib.Path(__file__).resolve().parent.parent
if len(sys.argv)!=3: raise SystemExit('usage: independent_actual.py PRIVATE_REPORT PRIVATE_RUN_DIR')
d=pathlib.Path(sys.argv[2]).resolve(strict=True);r=json.loads(pathlib.Path(sys.argv[1]).read_text())
assert r['status']=='pass' and r['scope']=='dedicated_server_no_players_no_rendering' and r['fixture']=='hopper-chain-temporal' and r['result_scope']=='temporal_and_inventories_exact_saved_cooldowns_observed_separately' and r['saved_cooldown_persistence_exact'] is False
j=r['jar'];assert j['version']=='1.21.8' and j['sha1']=='6bce4ef400e4efaa63a13d5e6f6b500be969ef81' and j['sha256']=='2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7' and j['size_bytes']==57555044
assert r['settings']=={'enable-query':'false','enable-rcon':'false','enable-status':'false','enforce-whitelist':'true','online-mode':'true','server-ip':'127.0.0.1','server-port':'0','white-list':'true'}
A=(8,201,8);B=(9,201,8);C=(10,201,8);floor={(x,200,8) for x in (8,9,10)}
hp={'enabled':'true','facing':'east'};cp={'facing':'north','type':'single','waterlogged':'false'}
assert r['geometry']=={'chest':list(C),'chest_properties':cp,'floors':[list(x) for x in sorted(floor)],'hopper_a':list(A),'hopper_b':list(B),'hopper_properties':hp,'insert_count':4,'insert_item':'minecraft:stone','margin_dimensions':[48]*3,'margin_origin':[-16,176,-16],'origin':[0,192,0]}
a,b=r['runs'];assert a['phase']=='temporal' and b['phase']=='restart'
for run in (a,b):assert run['ready'] is True and run['reported_server_version']=='1.21.8' and run['save_flush'] is True and type(run['exit_code'])is int and run['exit_code']==0
t=a['timeline'];start=t['freeze']['stable_game_time'];assert start==94 and t['freeze']['response']=='The game is frozen'
assert t['insertion']=={'game_time_after':start,'game_time_before':start,'ordered_barrier_verified':True,'request':'item replace block 8 201 8 container.0 with minecraft:stone 4'}
def items(n):return [{'count':n,'id':'minecraft:stone','slot':0}] if n else []
def obs(s,token,tick,counts,cd):
 assert s['token']=='MCHEADLESS_CHAIN_'+token and all(type(s[k])is int and s[k]==tick for k in ('game_time','game_time_before','game_time_after')) and s['contents_rechecked'] is True and s['controls_verified'] is True
 for k,v in zip(('a','b','chest'),counts):
  assert type(s[k+'_count'])is int and s[k+'_count']==v and s[k+'_items']==items(v)
  assert all(type(j['count'])is int and type(j['slot'])is int for j in s[k+'_items'])
 assert all(type(s[k])is int and s[k]==v for k,v in zip(('a_cooldown','b_cooldown'),cd))
obs(t['initial'],'INITIAL',start,(0,0,0),(0,0))
av,bv,cv=4,0,0;ac,bc=0,0;asent,crecv=[],[]
assert len(t['samples'])==35
for i,s in enumerate(t['samples']):
 out=inc=0
 if i:
  ac=max(0,ac-1)
  if av and ac==0:
   av-=1;out=1;ac=8
   if not bv:bc=8
   bv+=1;asent.append(i)
  bc=max(0,bc-1)
  if bv and bc==0:
   bv-=1;cv+=1;inc=1;bc=8;crecv.append(i)
  assert s['step']=={'after_game_time':start+i,'before_game_time':start+i-1,'request':'tick step 1t','response':'Stepping 1 tick(s)','stable_game_time':start+i}
 else:assert 'step' not in s
 assert s['offset_ticks']==i and s['observed_a_out']==out and s['observed_chest_in']==inc and av+bv+cv==4
 obs(s,'STEP_'+str(i),start+i,(av,bv,cv),(ac,bc))
assert asent==t['observed_a_out_offsets_ticks']==[1,9,17,25] and crecv==t['observed_chest_in_offsets_ticks']==[8,16,24,32] and t['coincident_edge_offsets_ticks']==[] and t['first_a_empty_offset_ticks']==25 and t['first_drained_offset_ticks']==32
assert t['unfreeze_response']=='The game is running normally' and t['post_unfreeze_settle']['requested_ticks']==20
obs(t['final'],'FINAL',151,(0,0,4),(0,0));obs(b['restart'],'RESTART',173,(0,0,4),(0,0))
def expected(p):
 if p in (A,B):return {'id':'minecraft:hopper','properties':hp}
 if p==C:return {'id':'minecraft:chest','properties':cp}
 return {'id':'minecraft:'+('stone' if p in floor else 'air'),'properties':{}}
def expected_be(pair):return [{'id':'minecraft:'+('chest' if p==C else 'hopper'),'items':items(4 if p==C else 0),'position':list(p),'transfer_cooldown':cd} for p,cd in zip((A,B,C),(*pair,None))]
for run,pair,match in ((a,(0,6),[34]),(b,(0,0),[])):
 p=run['saved_state'];assert p['phase']==run['phase'] and p['target_cells_verified']==4096 and p['margin_block_cells_verified']==110592 and p['non_air']==6 and p['block_entities_verified']==3 and p['a_count']==p['b_count']==0 and p['chest_count']==4
 assert [p['a_cooldown'],p['b_cooldown']]==list(pair) and p['live_frozen_cooldowns']==[0,0] and p['saved_cooldowns_equal_live'] is (pair==(0,0)) and p['matching_temporal_sample_offsets_ticks']==match
 assert match==[i for i,s in enumerate(t['samples']) if (s['a_count'],s['b_count'],s['chest_count'])==(0,0,4) and (s['a_cooldown'],s['b_cooldown'])==pair]
 raw=(d/p['snapshot_file']).read_bytes();assert hashlib.sha256(raw).hexdigest()==p['sha256'];s=json.loads(raw)
 assert s['origin']==[0,192,0] and s['dimensions']==[16]*3 and s['properties_preserved'] is True and len(s['states'])==4096 and s['block_entities']==expected_be(pair)
 for i,j in enumerate(s['states']):assert type(j)is int and 0<=j<len(s['palette']) and s['palette'][j]==expected((i%16,192+i//256,(i//16)%16))
sys.path.insert(0,str(ROOT/'mc-headless'))
from anvil_probe import read_region,parse_chunk
from hopper_chain_fixture import read_entities
region=d/'smoke-world/region';n=0;be={}
for cx in range(-1,2):
 for cz in range(-1,2):
  raw=read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz);parts=parse_chunk(raw,cx,cz)
  got=read_entities(raw,cx,cz);assert not(set(be)&set(got));be.update(got)
  for sy in range(11,14):
   p=parts[sy]
   for i in range(4096):assert p.entries[p.index_at(i)]==expected((16*cx+i%16,16*sy+i//256,16*cz+(i//16)%16));n+=1
assert n==110592 and set(be)=={A,B,C} and [be[A],be[B],be[C]]==expected_be((0,0))
print('PASS actual 38 bracketed observations incl restart, 34 exact ticks, chain edge/cooldown recurrence. 8192 linked closed cells, 6 BEs, final raw110592 +3 BEs. Temporal stored0/6 != live0/0; historical match34 only, no persistence equality.')
