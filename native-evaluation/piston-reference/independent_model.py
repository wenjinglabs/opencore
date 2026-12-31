"""Independent bounded piston predictor protocol, synthetic waits only."""
from pathlib import Path
import random,subprocess,json,sys
if len(sys.argv)!=2: raise SystemExit('usage: independent_model.py MODEL_BIN')
bin=Path(sys.argv[1]).resolve(strict=True);rng=random.Random(524718)
initial=('piston_retracted','stone','air');extended=('piston_extended','head_full','stone');done=('piston_retracted','air','stone')
pos=[[8,201,8],[9,201,8],[10,201,8]]
def moving(i,ext,src,p,name,props):return {'id':'minecraft:piston','position':pos[i],'facing':5,'facing_tag':'byte','extending':ext,'source':src,'boolean_tag':'byte','progress_decimal':str(p),'progress_tag':'float','progress':p,'moved_state':{'id':'minecraft:'+name,'properties':props}}
def expected(t,on,elapsed=None,was_released=False):
 bes=[None]*3
 if on:
  state=initial if elapsed==0 else extended
  if elapsed in (1,2):
   state=('piston_extended','moving','moving');p=(elapsed-1)*0.5
   bes[1]=moving(1,True,True,p,'piston_head',{'facing':'east','short':'false','type':'normal'})
   bes[2]=moving(2,True,False,p,'stone',{})
 elif was_released:
  state=extended if elapsed==0 else done
  if elapsed in (1,2):
   state=('moving','air','stone');p=(elapsed-1)*0.5
   bes[0]=moving(0,False,True,p,'piston',{'extended':'false','facing':'east'})
 else:state=initial
 assert state.count('stone')+sum(x is not None and x['moved_state']['id']=='minecraft:stone' for x in bes)==1
 return {'game_time':t,'source_on':on,'positions':{role:{'position':pos[i],'state':state[i],'moving_be':bes[i]} for i,role in enumerate(('base','front','target'))}}
def run(s):return subprocess.run([str(bin)],input=s.encode(),stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=5)
count=0
for k in range(512):
 t=rng.randrange(2**64-1-500000)
 ops=['observe'];want=[expected(t,False)]
 for i in range(5):
  n=rng.randint(1,4096);t+=n;ops.append('step\t'+str(n));want.append(expected(t,False))
 for on in (True,False):
  ops.append('power_on' if on else 'power_off');want.append(expected(t,on,0,not on));age=0
  for n in [1,1,1]+[rng.randint(1,4096) for _ in range(k%31)]:
   t+=n;age+=n;ops.append('step\t'+str(n));want.append(expected(t,on,age,not on))
 p=run(f"PIS1\t{want[0]['game_time']}\n"+'\n'.join(ops)+'\n')
 assert p.returncode==0 and not p.stderr
 assert json.loads(p.stdout)=={'schema_version':1,'scope':'isolated_ordinary_piston_one_stone_observed_subset','observations':want}
 count+=len(want)
bad=['','PIS1\t0\n','PIS1\t01\nobserve','PIS1\t0\nstep\t0','PIS1\t0\nstep\t4097','PIS1\t0\npower_off','PIS1\t0\npower_on\npower_on','PIS1\t0\npower_on\npower_off','PIS1\t0\npower_on\nstep\t2\npower_off','PIS1\t0\npower_on\nstep\t3\npower_off\npower_on','PIS1\t0\npower_on\nstep\t3\npower_off\nstep\t3\npower_on','PIS1\t18446744073709551615\nstep\t1','PIS1\t-1\nobserve','PIS1\t0\nstep\t01','PIS1\t0\nobserve\nunknown','PIS1\t0\n'+129*'observe\n','PIS1\t0\n'+4097*'A','PIS1\t0\r\nobserve']
for s in bad:
 p=run(s);assert p.returncode!=0 and not p.stdout
print(f'PASS {count} independent model observations (512 wait schedules), exact states+typed moving payload, {len(bad)} unsupported/overflow/malformed requests rejected with no partial stream.')
