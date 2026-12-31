#!/usr/bin/env python3
"""Actual cold/edit/shift/stationary render sequence, separate from CPU mesh-only."""
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
import csv,hashlib,os,statistics as st,subprocess,sys,tempfile
assert len(sys.argv)==5,'usage: run-render-pairs.py EXACT_025_HOST_PROOF CANDIDATE_HOST CPU_A,CPU_B OUT'
h=Path(__file__).resolve().parent;old,cand=map(lambda p:Path(p).resolve(),sys.argv[1:3]);pins=list(map(int,sys.argv[3].split(',')));out=Path(sys.argv[4]).resolve();assert len(pins)==2 and len(set(pins))==2 and set(pins)<=os.sched_getaffinity(0)and not out.is_relative_to(h.parents[1]);out.mkdir(mode=0o700);classes=out/'classes';classes.mkdir()
helper=h.parent/'scene3-transient-upload-study/BenchActualFinite.java';assert hashlib.sha256(helper.read_bytes()).hexdigest()=='4837075d208acc69a38f87649d6392bbac59d7c9d95fd249d8b2677b662078eb'
subprocess.run([os.environ['JAVAC'],'-encoding','UTF-8','-cp',str(old/'old100/classes'),'-d',str(classes),str(helper),str(h/'MeshRenderActualFinite.java')],check=True)
env=dict(os.environ,EGL_PLATFORM='surfaceless',LIBGL_ALWAYS_SOFTWARE='1',LP_NUM_THREADS='2',MESA_SHADER_CACHE_DISABLE='true');env.pop('LD_PRELOAD',None)
clocks=['draw_cpu_ns','draw_wall_ns','present_cpu_ns','present_wall_ns','total_cpu_ns','total_wall_ns'];proof_fields=['mode','sections','draws','hits','rebuilds','upload_bytes','pixel_sha256','state_sha256'];labels=['cold','stationary1','stationary2','aim','crafted','placed','edited_stay','far','far_stay','return']
fields=['affinity','pair','order','arm','profile','stage']+clocks+proof_fields
# Exact known trace row geometry/digest for previously approved baseline.
with (h.parent/'scene3-transient-upload-study/results/baseline-profile.csv').open()as f:original={(int(r['profile']),r['stage']):r for r in csv.DictReader(f)}
assert len(original)==20

def run_pin(a):
 raw=out/f'cpu{a}.csv';rows=[]
 with raw.open('x')as f:csv.DictWriter(f,fieldnames=fields).writeheader()
 for i in range(4):
  order='AB'if i%2==0 else 'BA';prior=None
  for arm in order:
   lib=old/'separate'if arm=='A'else cand
   with tempfile.TemporaryDirectory(dir=out,prefix='private.')as tmp:
    cmd=['taskset','-c',str(a),'java','-Xcheck:jni','-ea','-Xms96m','-Xmx160m',f'-Djava.library.path={lib}:{old/"old100"}','-cp',f'{classes}:{old/"old100/classes"}','io.opencore.voxelpreview.MeshRenderActualFinite',tmp]
    r=subprocess.run(cmd,check=True,capture_output=True,text=True,env=env,timeout=180);lines=[l.split(',')for l in r.stdout.splitlines()if l.startswith('FRAME,')];assert len(lines)==20 and all(len(v)==17 for v in lines),r.stdout[-500:]
    batch=[]
    for n,l in enumerate(lines):
     p,label=n//10,labels[n%10];assert l[1:3]==[str(p),label];v=list(map(int,l[3:15]));assert len(v)==12 and all(x>0 for x in v[:6]);assert v[4]>=v[0]+v[2]and v[5]>=v[1]+v[3]
     o=original[p,label];assert v[6]==int(o['receipt_mode'])and v[7]==18 and v[8]==int(o['draw_calls'])and v[9]==int(o['hits'])and v[10]==int(o['rebuilds'])and v[11]==int(o['receipt_upload_bytes'])and l[-2]==o['pixel_sha256']
     assert all(len(z)==64 and set(z)<=set('0123456789abcdef')for z in l[-2:]);batch.append(dict(zip(fields,[a,i,order,arm,p,label,*v,*l[-2:]])))
    proof=[tuple(x[k]for k in proof_fields)for x in batch];assert prior is None or prior==proof;prior=proof;rows.extend(batch)
    with raw.open('a')as f:csv.DictWriter(f,fieldnames=fields).writerows(batch)
    print(a,i,arm,'20 exact frames',flush=True)
 return rows
with ThreadPoolExecutor(max_workers=2)as pool:rows=[r for group in pool.map(run_pin,pins)for r in group]
with (out/'samples.csv').open('x')as f:w=csv.DictWriter(f,fieldnames=fields);w.writeheader();w.writerows(rows)
result=[]
for a in pins:
 for p in (0,1):
  for label in labels:
   for clock in clocks:
    x=[next(r[clock]for r in rows if (r['affinity'],r['pair'],r['profile'],r['stage'],r['arm'])==(a,i,p,label,'A'))for i in range(4)];y=[next(r[clock]for r in rows if (r['affinity'],r['pair'],r['profile'],r['stage'],r['arm'])==(a,i,p,label,'B'))for i in range(4)];d=[100*(b/a-1)for a,b in zip(x,y)];result.append(dict(affinity=a,profile=p,stage=label,clock=clock,a_median_ns=st.median(x),b_median_ns=st.median(y),paired_median_pct=st.median(d),worst_paired_pct=max(d),wins=sum(b<a for a,b in zip(x,y)),ties=sum(a==b for a,b in zip(x,y))))
assert len(rows)==320 and len(result)==240
with (out/'summary.csv').open('x')as f:w=csv.DictWriter(f,fieldnames=list(result[0]));w.writeheader();w.writerows(result)
print('PASS 320 measured exact actual frames/16 fresh JVMs/8 balanced pairs, 320 separate warm frames')
