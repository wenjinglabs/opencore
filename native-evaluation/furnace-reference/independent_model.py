"""Independent furnace protocol/model oracle; no official server execution."""
import json,random,subprocess,pathlib,sys
if len(sys.argv)!=2: raise SystemExit('usage: independent_model.py MODEL_BIN')
binary=pathlib.Path(sys.argv[1]).resolve(strict=True)
rng=random.Random(2581)
def run(t):return subprocess.run([str(binary)],input=t.encode(),stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=5)
def obs(start,age=None):
 v=(0,0,0) if age is None else (int(age<200),int(age==0),int(age>=200))
 lit=age is not None and 1<=age<=1600
 s=(age if 1<=age<200 else 0) if age is not None else 0
 counters={'cook_spent':s,'cook_total':200 if age is not None else 0,'fuel_remaining':max(0,1601-age) if age else 0,'fuel_total':1600 if age else 0}
 return {'game_time':start+(age or 0),'input_count':v[0],'fuel_count':v[1],'output_count':v[2],'lit':lit,'counters':counters,'items':[{'slot':i,'id':name,'count':1} for i,name in enumerate(('minecraft:cobblestone','minecraft:coal','minecraft:stone')) if v[i]]}
n=0
for j in range(192):
 start=rng.randrange(2**64-1-1_000_000)
 ops=['observe','insert_recipe'];pred=[obs(start),obs(start,0)];age=0
 edges=[1,198,1,1,1399,1,1,1] if j%3==0 else []
 for k in range(110):
  if k<len(edges):d=edges[k]
  else:d=rng.randint(0,4096)
  if d:ops.append('step\t'+str(d));age+=d
  else:ops.append('observe')
  pred.append(obs(start,age))
 p=run('FUR1\t'+str(start)+'\n'+'\n'.join(ops)+'\n')
 assert p.returncode==0 and not p.stderr
 a=json.loads(p.stdout);assert a=={'schema_version':1,'scope':'isolated_single_furnace_recipe_observed_subset','observations':pred};n+=len(pred)
invalid=['','FUR1\t0\n','FUR1\t-1\nobserve\n','FUR1\t01\nobserve','FUR1\t0\nstep\t1','FUR1\t0\ninsert_recipe\ninsert_recipe','FUR1\t0\ninsert_recipe\nstep\t0','FUR1\t0\ninsert_recipe\nstep\t4097','FUR1\t0\ninsert_recipe\nstep\t01','FUR1\t0\ninsert_recipe\nstep\t+1','FUR1\t0\r\nobserve','FUR1\t0\nobserve\n\n','FUR1\t18446744073709551615\ninsert_recipe\nstep\t1','FUR1\t18446744073709551616\nobserve','FUR1\t0\n'+128*'observe\n'+'observe\n','FUR1\t0\n'+4097*'X','FUR1\t0\nobserve\nunknown']
for t in invalid:
 p=run(t);assert p.returncode!=0 and not p.stdout,repr(t[:100])
p=run('FUR1\t18446744073709551614\ninsert_recipe\nstep\t1\n')
assert p.returncode==0 and json.loads(p.stdout)['observations']==[obs(2**64-2,0),obs(2**64-2,1)]
print(f'PASS {n} independent model observations: random batch sizes, 64 edge-rich traces, high u64 clocks; {len(invalid)} malformed/unsupported atomic stream rejects + MAX exact step.')
