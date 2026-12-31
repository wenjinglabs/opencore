"""Independent falling subset prediction and hostile actual report checks."""
import json,subprocess,pathlib,struct,math,tempfile,random,copy,sys
D=pathlib.Path(__file__).resolve().parent
if len(sys.argv)!=4: raise SystemExit('usage: independent_actual.py MODEL_BIN PRIVATE_REPORT PRIVATE_RUN_DIR')
V=pathlib.Path(sys.argv[1]).resolve(strict=True)
source=pathlib.Path(sys.argv[2]).resolve(strict=True)
snapshots=pathlib.Path(sys.argv[3]).resolve(strict=True)
def run(start,actions,good=True):
 p=subprocess.run([str(V)],input=f'FALL1\t{start}\n'+'\n'.join(actions)+'\n',text=True,capture_output=True,timeout=5)
 assert (p.returncode==0)==good,(p.returncode,p.stdout,p.stderr)
 if not good:assert p.stdout=='';return None
 r=json.loads(p.stdout);assert r['scope']=='isolated_fitted_falling_sand_column' and r['schema_version']==1 and r['queue_parity'] is True
 return r['observations']
def compare(a,b):
 assert a['game_time']==b['game_time'] and a['support_present'] is b['support_present'] and a['original_sand'] is b['original_sand'] and a['landing_sand'] is b['landing_sand']
 assert (a['entity'] is None)==(b['entity'] is None)
 if a['entity'] is not None:
  for key in ('position','motion'):
   assert len(a['entity'][key])==len(b['entity'][key])==3
   for x,y in zip(a['entity'][key],b['entity'][key]):assert struct.pack('>d',x)==struct.pack('>d',y)
rng=random.Random(7438);total=0
for test in range(90):
 start=rng.randrange(0,2**64-140);now=start;removed=None;y=205.;v=0.;landed=False;acts=[];obs=[]
 for i in range(1+rng.randrange(127)):
  action='observe' if removed is None else rng.choice(('observe','step','step','step'))
  if removed is None and rng.randrange(7)==0:action='remove_support';removed=now
  if action=='step':
   now+=1
   if now-removed>=2 and not landed:
    v-=.04;y+=v
    if y<=201:landed=True
    else:v*=.98
  entity=None if removed is None or now-removed<2 or landed else {'position':[8.5,y,8.5],'motion':[0.,v,0.]}
  obs.append({'game_time':now,'support_present':removed is None,'original_sand':removed is None or now-removed<2,'landing_sand':landed,'entity':entity});acts.append(action)
 out=run(start,acts);assert len(out)==len(obs)
 for a,b in zip(obs,out):compare(a,b);total+=1
for start,acts in [(0,['step']),(0,['remove_support','remove_support']),(2**64-1,['remove_support']),(2**64-2,['remove_support','step','step','step']),('00',['observe']),('0\t1',['observe']),(0,['observe']*129),(0,['step 2'])]:
 run(start,acts,False)
print('PASS independent model randomized observations',total,'and eight invalid/overflow traces')
with tempfile.TemporaryDirectory() as tmp:
 report=pathlib.Path(tmp)/'report.json';report.write_bytes(source.read_bytes())
 def execute(expect):
  p=subprocess.run(['python3',str(D/'verify_reference.py'),'--model-bin',str(V),'--report',str(report),'--snapshots',str(snapshots)],capture_output=True,text=True)
  assert (p.returncode==0)==expect,(p.returncode,p.stdout,p.stderr)
 execute(True)
 n=0
 def test(fn):
  global n
  doc=json.loads(source.read_bytes());fn(doc);report.write_text(json.dumps(doc));execute(False);n+=1
 def samp(r,i=2):return r['runs'][0]['timeline']['samples'][i]
 for key,value in [('scope','synthetic_protocol_fixture'),('status','failed'),('schema_version',True),('fixture','redstone-lines')]:test(lambda r,k=key,v=value:r.update({k:v}))
 for key,value in [('ready',False),('save_flush',False),('exit_code',True),('reported_server_version','1.21.7')]:test(lambda r,k=key,v=value:r['runs'][0].update({k:v}))
 for key,value in [('entity_count',True),('original_sand',True),('game_time_after',91),('support_present',True)]:test(lambda r,k=key,v=value:samp(r).update({k:v}))
 test(lambda r:samp(r)['step'].update(after_game_time=91))
 test(lambda r:samp(r)['entity'].update(block_state='minecraft:gravel'))
 test(lambda r:samp(r)['entity']['motion_decimal'].__setitem__(1,'-0.039200000000000004'))
 def perturb(r):
  e=samp(r)['entity'];nextv=math.nextafter(e['motion'][1],-math.inf);e['motion'][1]=nextv;e['motion_decimal'][1]=str(nextv)
 test(perturb)
 test(lambda r:r['runs'][1]['restart_predicate'].update(entity_count=False))
 test(lambda r:r['runs'][0]['saved_state'].update(sha256='0'*64))
 test(lambda r:r['runs'][0]['saved_state'].update(margin_block_cells_verified=0))
 print('PASS actual wrapper +',n,'malformed proof/bit exactness negatives')
