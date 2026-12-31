"""Independent actual ordinary piston phase and typed moving entity proof."""
import pathlib,json,hashlib,sys,struct
ROOT=pathlib.Path(__file__).resolve().parent.parent
if len(sys.argv)!=3: raise SystemExit('usage: independent_actual.py PRIVATE_REPORT PRIVATE_RUN_DIR')
d=pathlib.Path(sys.argv[2]).resolve(strict=True);r=json.loads(pathlib.Path(sys.argv[1]).read_text())
assert r['status']=='pass' and r['moving_be_complete'] is True and r['scope']=='dedicated_server_no_players_no_rendering' and r['fixture']=='ordinary-piston-temporal'
j=r['jar'];assert j['version']=='1.21.8' and j['sha1']=='6bce4ef400e4efaa63a13d5e6f6b500be969ef81' and j['sha256']=='2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7' and j['size_bytes']==57555044
assert r['settings']=={'enable-query':'false','enable-rcon':'false','enable-status':'false','enforce-whitelist':'true','online-mode':'true','server-ip':'127.0.0.1','server-port':'0','white-list':'true'}
BASE=(8,201,8);FRONT=(9,201,8);TARGET=(10,201,8);P=(7,201,8)
assert r['geometry']=={'base':list(BASE),'front':list(FRONT),'margin_dimensions':[48]*3,'margin_origin':[-16,176,-16],'origin':[0,192,0],'piston_facing':'east','piston_type':'ordinary','power_block':'minecraft:redstone_block','power_source':list(P),'pushed_block':'minecraft:stone','target':list(TARGET)}
a,b=r['runs'];assert a['phase']=='temporal' and b['phase']=='restart'
for run in (a,b):assert run['ready'] is True and run['reported_server_version']=='1.21.8' and run['save_flush'] is True and type(run['exit_code'])is int and run['exit_code']==0
t=a['timeline'];start=t['freeze']['stable_game_time'];assert start==89 and t['freeze']['response']=='The game is frozen'
prop={'extended':'false','facing':'east'};head={'facing':'east','short':'false','type':'normal'}
states={'piston_retracted':{'id':'minecraft:piston','properties':prop},'head_full':{'id':'minecraft:piston_head','properties':head},'stone':{'id':'minecraft:stone','properties':{}},'air':{'id':'minecraft:air','properties':{}}}
def be(p,moved,ext,src,progress):
 return {'contents_rechecked':True,'status':'typed_verified','data':{'boolean_tag':'byte','extending':ext,'facing':5,'facing_tag':'byte','id':'minecraft:piston','moved_state':states[moved],'position':list(p),'progress':progress,'progress_decimal':str(progress),'progress_tag':'float','source':src}}
def check(s,token,tick,on,slots,bes=(None,None,None)):
 assert s['token']=='MCHEADLESS_PISTON_'+token and all(type(s[k])is int and s[k]==tick for k in ('game_time','game_time_before','game_time_after')) and s['source_on'] is on and s['source_predicate_verified'] is True
 for role,p,st,v in zip(('base','front','target'),(BASE,FRONT,TARGET),slots,bes):
  row=s['positions'][role];assert row=={'position':list(p),'state':st,'moving_be':v}
  if v:
   x=row['moving_be']['data'];assert type(x['facing'])is int and type(x['extending'])is bool and type(x['source'])is bool and struct.pack('>f',x['progress'])==struct.pack('>f',float(x['progress_decimal']))
 assert sum(i=='stone' for i in slots)+sum(v is not None and v['data']['moved_state']==states['stone'] for v in bes)==1
initial=('piston_retracted','stone','air');extended=('piston_extended','head_full','stone');done=('piston_retracted','air','stone')
check(t['initial'],'INITIAL',start,False,initial)
count=0
for phase,k,off,on in [('EXTEND','extension_samples',0,True),('RETRACT','retraction_samples',5,False)]:
 assert t['power_on' if on else 'power_off']=={'game_time_after':start+off,'game_time_before':start+off,'response':'Changed the block at 7, 201, 8','source_on':on}
 assert len(t[k])==6
 for i,s in enumerate(t[k]):
  tick=start+off+i
  assert s['offset_ticks']==off+i and s['phase_offset_ticks']==i
  if i:assert s['step']=={'after_game_time':tick,'before_game_time':tick-1,'request':'tick step 1t','response':'Stepping 1 tick(s)','stable_game_time':tick}
  else:assert 'step' not in s
  if i==0:check(s,phase+'_0',tick,on,initial if on else extended)
  elif i<3:
   prog=(i-1)*0.5
   if on:check(s,phase+'_'+str(i),tick,on,('piston_extended','moving','moving'),(None,be(FRONT,'head_full',True,True,prog),be(TARGET,'stone',True,False,prog)));count+=2
   else:check(s,phase+'_'+str(i),tick,on,('moving','air','stone'),(be(BASE,'piston_retracted',False,True,prog),None,None));count+=1
  else:check(s,phase+'_'+str(i),tick,on,extended if on else done)
assert count==t['moving_be_samples']==t['moving_be_typed_verified_samples']==6 and t['moving_be_complete'] is True
assert t['first_extended_settled_phase_offset_ticks']==t['first_retracted_settled_phase_offset_ticks']==3 and t['extension_moving_phase_offsets_ticks']==t['retraction_moving_phase_offsets_ticks']==[1,2]
assert t['unfreeze_response']=='The game is running normally' and t['post_unfreeze_settle']['requested_ticks']==20
check(t['final'],'FINAL',122,False,done);check(b['restart'],'RESTART',144,False,done)
def expected(p):return states['piston_retracted' if p==BASE else 'stone' if p==TARGET else 'air']
for run in (a,b):
 p=run['saved_state'];assert p['phase']==run['phase'] and p['target_cells_verified']==4096 and p['margin_block_cells_verified']==110592 and p['non_air']==2 and p['margin_block_entities_verified_empty'] is True
 raw=(d/p['snapshot_file']).read_bytes();assert hashlib.sha256(raw).hexdigest()==p['sha256'];s=json.loads(raw)
 assert s['origin']==[0,192,0] and s['dimensions']==[16]*3 and s['properties_preserved'] is True and len(s['states'])==4096 and s['block_entities']==[]
 for i,j in enumerate(s['states']):assert type(j)is int and 0<=j<len(s['palette']) and s['palette'][j]==expected((i%16,192+i//256,(i//16)%16))
sys.path.insert(0,str(ROOT/'mc-headless'))
from anvil_probe import read_region,parse_chunk
from piston_timing_fixture import require_empty_margin_entities
region=d/'smoke-world/region';n=0
for cx in range(-1,2):
 for cz in range(-1,2):
  raw=read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz);parts=parse_chunk(raw,cx,cz);require_empty_margin_entities(raw,cx,cz)
  for sy in range(11,14):
   p=parts[sy]
   for i in range(4096):assert p.entries[p.index_at(i)]==expected((16*cx+i%16,16*sy+i//256,16*cz+(i//16)%16));n+=1
assert n==110592
print('PASS 15 frozen actual samples incl restart (14 temporal),10 exact step requests and 6 typed moving BE observations byte5/boolean bytes/float0,.5, static-or-moving exact stone conservation; extend/retract both settle3. 8192 SHA-linked closed cells, final raw110592, zero resting BE.')
