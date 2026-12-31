"""Independent observed lamp timing/closed state/protocol oracle. No game run."""
import pathlib,json,subprocess,hashlib,sys,random
ROOT=pathlib.Path(__file__).resolve().parent.parent
if len(sys.argv)!=4: raise SystemExit('usage: independent_actual.py MODEL_BIN PRIVATE_REPORT PRIVATE_RUN_DIR')
model=pathlib.Path(sys.argv[1]).resolve(strict=True)
d=pathlib.Path(sys.argv[3]).resolve(strict=True)
r=json.loads(pathlib.Path(sys.argv[2]).read_text())
assert r['status']=='pass' and r['fixture']=='direct-lamp-temporal' and r['scope']=='dedicated_server_no_players_no_rendering'
jar=r['jar'];assert jar['version']=='1.21.8' and jar['sha1']=='6bce4ef400e4efaa63a13d5e6f6b500be969ef81' and jar['size_bytes']==57555044
a,b=r['runs'];assert a['phase']=='temporal' and b['phase']=='restart'
for x in (a,b):assert x['ready'] is True and x['save_flush'] is True and x['exit_code']==0 and x['reported_server_version']=='1.21.8'
assert b['restart_predicate_verified'] is True
t=a['timeline'];start=t['freeze']['stable_game_time'];assert start==83 and t['freeze']['response']=='The game is frozen'
assert t['setup']['preload']['requested_ticks']==40 and t['setup']['settle']['requested_ticks']==40 and t['post_unfreeze_settle']['requested_ticks']==20
def command(c,time,on):
 assert c=={'source_on':on,'game_time':time,'after_game_time':time,'response':'Changed the block at 8, 200, 8'}
def sample(s,time,on,lit,token,offset=None,step=False):
 assert s['token']==token and s['game_time']==s['game_time_before']==s['game_time_after']==time
 assert s['source_on'] is on and s['lamp_lit'] is lit and s['source_predicate_verified'] is True and type(s['predicate_count']) is int and s['predicate_count']==1
 if offset is not None:assert s['offset_ticks']==offset
 if step:assert s['step']=={'request':'tick step 1t','response':'Stepping 1 tick(s)','before_game_time':time-1,'after_game_time':time,'stable_game_time':time}
 else:assert 'step' not in s
 return {'game_time':time,'source_on':on,'lamp_lit':lit}
observations=[sample(t['initial'],83,True,True,'MCHEADLESS_LAMP_INITIAL')];acts=['observe']
command(t['removal_command'],83,False);assert t['first_unlit_offset']==4
for i,s in enumerate(t['removal_samples']):
 observations.append(sample(s,83+i,False,i<4,f'MCHEADLESS_LAMP_REMOVE_{i}',i,i>0));acts.append('step' if i else 'source_off')
command(t['restore_command'],89,True);assert t['first_restored_lit_offset']==0
observations.append(sample(t['restoration_samples'][0],89,True,True,'MCHEADLESS_LAMP_RESTORE_0',0));acts.append('source_on')
p=t['repower_before_due_trial'];command(p['removal_command'],89,False);command(p['restoration_command'],90,True)
observations.extend([sample(p['samples'][0],89,False,True,'MCHEADLESS_LAMP_CANCEL_REMOVE_0',0),
 sample(p['samples'][1],90,False,True,'MCHEADLESS_LAMP_CANCEL_REMOVE_1',1,True),
 sample(p['samples'][2],90,True,True,'MCHEADLESS_LAMP_CANCEL_RESTORE_1',1)])
acts+=['source_off','step','source_on']
for i,s in enumerate(p['samples'][3:],2):
 observations.append(sample(s,89+i,True,True,f'MCHEADLESS_LAMP_CANCEL_POWERED_{i}',i,True));acts.append('step')
assert len(observations)==17 and observations[-1]['game_time']==95
def run(start,acts,ok=True):
 p=subprocess.run([str(model.resolve())],input=f'LAMP1\t{start}\n'+'\n'.join(acts)+'\n',text=True,capture_output=True,timeout=8)
 assert (p.returncode==0)==ok,(p.returncode,p.stdout,p.stderr)
 if not ok:assert not p.stdout;return None
 o=json.loads(p.stdout);assert o['queue_parity'] is True and o['scope']=='direct_lamp_validated_subset';return o['observations']
assert run(83,acts)==observations
# Independent deadline/state oracle, random valid sequences including
# repower and then subsequent removal only after the prior due processed.
rng=random.Random(543)
count=0
for trial in range(120):
 now=rng.randrange(0,2**64-400);initial=now;on=True;lit=True;due=None;out=[];actions=[]
 for i in range(115):
  action=rng.choice(['observe','source_off','source_on','step','step'])
  if action=='source_off' and on and lit and due is not None:action='step'
  if action=='source_off' and on:
   if lit:due=now+4
   on=False
  elif action=='source_on' and not on:
   on=True;lit=True
  elif action=='step':
   now+=1
   if due==now:
    if not on:lit=False
    due=None
  actions.append(action);out.append({'game_time':now,'source_on':on,'lamp_lit':lit})
 assert run(initial,actions)==out;count+=len(out)
for start,acts in [(2**64-3,['source_off']),(2**64-1,['step']),(3,['source_off','source_on','source_off']),('03',['observe']),('0\textra',['observe']),(0,['step 2']),(0,['observe']*129)]:
 run(start,acts,False)
print('PASS independent model + actual17 observations; randomized valid',count,'observations, 7 invalid traces rejected')
source=(8,200,8);lamp=(9,200,8)
air={'id':'minecraft:air','properties':{}}
def expected(pos):
 if pos==source:return {'id':'minecraft:redstone_block','properties':{}}
 if pos==lamp:return {'id':'minecraft:redstone_lamp','properties':{'lit':'true'}}
 return air
for run in [a,b]:
 q=run['saved_state'];assert q['margin_block_cells_verified']==110592 and q['target_cells_verified']==4096 and q['non_air']==2
 p=d/q['snapshot_file'];raw=p.read_bytes();assert hashlib.sha256(raw).hexdigest()==q['sha256'];s=json.loads(raw)
 assert s['origin']==[0,192,0] and len(s['states'])==4096 and s['order']=='x-fastest,z-next,y-last'
 for i,k in enumerate(s['states']):assert s['palette'][k]==expected((i%16,192+i//256,(i//16)%16))
# Final closed raw margin separate verifier.
sys.path.insert(0,str(ROOT/'mc-headless'))
from anvil_probe import read_region,parse_chunk
region=d/'smoke-world/region';n=0
for cx in range(-1,2):
 for cz in range(-1,2):
  parts=parse_chunk(read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz),cx,cz)
  for sy in range(11,14):
   p=parts[sy]
   for i in range(4096):
    assert p.entries[p.index_at(i)]==expected((16*cx+i%16,16*sy+i//256,16*cz+(i//16)%16));n+=1
assert n==110592
print('PASS actual two clean boots, 8192 SHA-matched saved target cells + independent final closed raw margin 110592; no pending event persistence proof')
