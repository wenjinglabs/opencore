#!/usr/bin/env python3
"""Actual paired host ABI route comparison. CPU and wall, no phone claim."""
from pathlib import Path
import csv,os,statistics,subprocess,sys,tempfile
if len(sys.argv)!=4:raise SystemExit("usage: run-cpu-pairs.py HOST_PROOF CPU_A,CPU_B OUT")
h=Path(__file__).resolve().parent;host=Path(sys.argv[1]).resolve();out=Path(sys.argv[3]).resolve();out.mkdir(parents=True,exist_ok=False)
pins=list(map(int,sys.argv[2].split(',')));assert len(pins)==2 and pins[0]!=pins[1] and set(pins)<=os.sched_getaffinity(0)
assert not out.is_relative_to(h.parents[2])
javac=os.environ['JAVAC'];classes=out/'classes';classes.mkdir()
old=host/'old100';subprocess.run([javac,'-encoding','UTF-8','-cp',str(old/'classes'),'-d',str(classes),str(h/'tests/CombinedRouteCpu.java')],check=True)
env=dict(os.environ,EGL_PLATFORM="surfaceless",LIBGL_ALWAYS_SOFTWARE="1",LP_NUM_THREADS="2",MESA_SHADER_CACHE_DISABLE="true")
rows=[]
fields=['affinity','route','workload','pair','order','variant','operations','cpu_ns','wall_ns','digest']
with (out/'pairs.csv').open('x') as f:csv.DictWriter(f,fieldnames=fields).writeheader()
for cpu in pins:
 for route in ('D224','F256'):
  for work in ('hot','cold'):
   for pair in range(8):
    order=('separate','common') if pair%2==0 else ('common','separate');proof=None
    for variant in order:
     with tempfile.TemporaryDirectory(prefix='private.',dir=out) as tmp:
      libs=f'{host/variant}:{old}';cp=f'{classes}:{old/"classes"}'
      cmd=['taskset','-c',str(cpu),'java','-Xcheck:jni','-ea','-Xms64m','-Xmx128m','-Djava.library.path='+libs,'-cp',cp,'io.opencore.voxelpreview.CombinedRouteCpu',route,work,tmp]
      r=subprocess.run(cmd,env=env,check=True,capture_output=True,text=True,timeout=120)
      found=[x.split(',') for x in r.stdout.splitlines() if x.startswith('RESULT,')]
      assert len(found)==1 and len(found[0])==7
      _,rr,ww,n,cn,wn,digest=found[0];n,cn,wn=map(int,(n,cn,wn));assert rr==route and ww==work and n==(512 if work=='hot' else 8) and cn>0 and wn>0 and len(digest)==16
      curr=(n,digest);assert proof is None or proof==curr;proof=curr
      rows.append(dict(affinity=cpu,route=route,workload=work,pair=pair,order='AB' if pair%2==0 else 'BA',variant=variant,operations=n,cpu_ns=cn,wall_ns=wn,digest=digest))
      with (out/'pairs.csv').open('a') as f:csv.DictWriter(f,fieldnames=fields).writerow(rows[-1])
      print(cpu,route,work,pair,variant,cn,wn,digest,flush=True)
p95=lambda xs: sorted(xs)[(95*len(xs)+99)//100-1]
lines=[]
for cpu in pins:
 for route in ('D224','F256'):
  for work in ('hot','cold'):
   subset=[r for r in rows if (r['affinity'],r['route'],r['workload'])==(cpu,route,work)]
   for clock in ('cpu_ns','wall_ns'):
    a=[r[clock] for r in subset if r['variant']=='separate'];b=[r[clock] for r in subset if r['variant']=='common'];assert len(a)==len(b)==8
    changes=[100*(y/x-1) for x,y in zip(a,b)]
    lines.append(dict(affinity=cpu,route=route,workload=work,clock=clock,a_median_ns=statistics.median(a),b_median_ns=statistics.median(b),a_p95_ns=p95(a),b_p95_ns=p95(b),median_paired_pct=statistics.median(changes),worst_paired_pct=max(changes),wins=sum(y<x for x,y in zip(a,b))))
with (out/'summary.csv').open('w') as f:
 w=csv.DictWriter(f,fieldnames=list(lines[0]));w.writeheader();w.writerows(lines)
print('PASS exact paired digests',len(rows),'actual JDK route runs')
