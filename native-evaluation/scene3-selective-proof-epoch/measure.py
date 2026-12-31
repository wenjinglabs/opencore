#!/usr/bin/env python3
"""Paired exact proof-only and completed pbuffer synthetic scene measurements."""
from pathlib import Path
import os,sys,csv,hashlib,subprocess,statistics as S
p=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();kind=sys.argv[3];out.mkdir(parents=True,exist_ok=False)
env=dict(os.environ,EGL_PLATFORM='surfaceless',LIBGL_ALWAYS_SOFTWARE='1',LP_NUM_THREADS='2',MESA_SHADER_CACHE_DISABLE='true')
modes={'ro':['proof-far','draw-far-diag','draw-warm-cache'],'ed':['proof-edit','draw-edit-cache','draw-edit-diag','draw-warm-cache']}
if kind=='bench'and os.environ.get('BENCH_CASES'):
 sel=os.environ['BENCH_CASES'].split(',');assert set(sel)<={r+':'+m for r,ms in modes.items()for m in ms}
 modes={r:[m for m in ms if r+':'+m in sel]for r,ms in modes.items()}
keys=['mode','frame','thread_ns','process_ns','wall_ns','alloc','realloc','requested_extra','requested_live','proof_peak','proof_bytes','draws','hits','rebuilds','upload_bytes','selected','digest']
def one(route,mode,arm,cpu,args=()):
 q=subprocess.run(['taskset','-c',str(cpu),str(p/(route+'-'+arm)),mode,*args],env=env,text=True,capture_output=True)
 if q.returncode:raise RuntimeError((route,mode,arm,q.stderr[-3000:]))
 assert 'llvmpipe' in q.stderr
 rows=[]
 for l in q.stdout.splitlines():
  x=dict(zip(keys,l.split(','),strict=True))
  for k in keys[1:-1]:x[k]=int(x[k])
  assert x['mode']==mode and x['frame']==len(rows) and x['thread_ns']>0 and x['wall_ns']>0
  rows.append(x)
 assert rows and len({r['digest']for r in rows})==1
 return rows
def equal(a,b):
 assert len(a)==len(b)
 for x,y in zip(a,b):
  for k in keys:
   if k not in ('thread_ns','process_ns','wall_ns','requested_live'):assert x[k]==y[k],(k,x,y)
def sha(p):return hashlib.file_digest(p.open('rb'),'sha256').hexdigest()
cpus=list(map(int,os.environ.get('BENCH_CPUS','1,8').split(',')));assert cpus and len(set(cpus))==len(cpus) and all(c in os.sched_getaffinity(0)for c in cpus)
if kind=='oracle':
 with (out/'exact.txt').open('w')as f:
  for route,ms in modes.items():
   for mode in ms:
    a=out/'A.trace';b=out/'B.trace';ra=one(route,mode,'A',cpus[0],(str(a),));rb=one(route,mode,'B',cpus[0],(str(b),));equal(ra,rb)
    subprocess.run(['cmp',str(a),str(b)],check=True)
    assert sha(a)==sha(b)
    line=f'PASS {route} {mode} exact {len(ra)} operations/{0 if mode.startswith("proof-")else len(ra)*160*120} rendered pixel positions, {a.stat().st_size} bytes SHA256={sha(a)} actual exact independent proof/{"CPU only" if mode.startswith("proof-") else "RGBA8+D24"} and pose/stamps/cells'
    print(line,flush=True);f.write(line+'\n');f.flush();a.unlink();b.unlink()
elif kind=='bench':
 pairs=int(os.environ.get('BENCH_PAIRS','8'));assert 4<=pairs<=24 and pairs%2==0
 raw=[];summ=[]
 def q90(a):return sorted(a)[(len(a)*9+9)//10-1]
 def q95(a):return sorted(a)[(len(a)*19+19)//20-1]
 for cpu in cpus:
  for route,ms in modes.items():
   for mode in ms:
    block=[]
    for i in range(pairs):
     order='AB'if i%2==0 else 'BA';d={}
     for arm in order:
      d[arm]=one(route,mode,arm,cpu)
      block.extend(dict(cpu=cpu,route=route,pair=i,order=order,arm=arm,**v)for v in d[arm])
     equal(d['A'],d['B'])
    raw+=block;a=[x for x in block if x['arm']=='A'];b=[x for x in block if x['arm']=='B']
    row=dict(cpu=cpu,route=route,mode=mode,pairs=pairs,ops_per_arm=len(a))
    for k in ['thread_ns','process_ns','wall_ns']:
     ratios=[sum(v[k]for v in b if v['pair']==i)/sum(u[k]for u in a if u['pair']==i)for i in range(pairs)]
     row[k+'_paired_median_ratio']=S.median(ratios);row[k+'_paired_p90_ratio']=q90(ratios)
     for s,z in [('A',a),('B',b)]:row[k+'_op_median_'+s]=S.median([v[k]for v in z]);row[k+'_op_p95_'+s]=q95([v[k]for v in z])
     row[k+'_wins']=sum(v<1 for v in ratios)
    for k in ['alloc','realloc','draws','hits','rebuilds','upload_bytes']:
     row[k+'_sum_A']=sum(v[k]for v in a);row[k+'_sum_B']=sum(v[k]for v in b)
    for k in ['requested_extra','requested_live','proof_peak']:
     row[k+'_peak_A']=max(v[k]for v in a);row[k+'_peak_B']=max(v[k]for v in b)
    summ.append(row);print(row,flush=True)
    with (out/'raw.csv').open('w')as f:
     w=csv.DictWriter(f,fieldnames=['cpu','route','pair','order','arm']+keys);w.writeheader();w.writerows(raw)
    with (out/'summary.csv').open('w')as f:
     w=csv.DictWriter(f,fieldnames=list(row));w.writeheader();w.writerows(summ)
 print('PASS',len(summ)*pairs,'balanced actual groups',len(raw),'operation/frame rows')
else:raise SystemExit('oracle or bench')
