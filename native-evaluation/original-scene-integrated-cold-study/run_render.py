#!/usr/bin/env python3
import csv,subprocess,os,sys
from pathlib import Path
p=Path(sys.argv[1]);cpu=sys.argv[2]
env=dict(os.environ,EGL_PLATFORM='surfaceless',LIBGL_ALWAYS_SOFTWARE='1',LP_NUM_THREADS='1',MESA_SHADER_CACHE_DISABLE='true')
proc={v:subprocess.Popen(['taskset','-c',cpu,str(p/v/'render-bench')],stdin=subprocess.PIPE,stdout=subprocess.PIPE,encoding='utf-8',bufsize=1,env=env) for v in ('A','F')}
def sample(v,w,mode,n):
 q=proc[v];q.stdin.write(f'{w} {mode} {n}\n');q.stdin.flush();row=q.stdout.readline().strip().split(',');assert len(row)==6,(v,w,mode,n,row,q.poll());return row
out=csv.writer(sys.stdout,lineterminator='\n');out.writerow(['case','work','comparison','pair','order','repetitions','sections','a_cpu_ns','b_cpu_ns','a_wall_ns','b_wall_ns','cache_frames','diagnostic_frames','exact_digest'])
try:
 for work in ('open_draw','shift_draw'):
  for mode in ('diagnostic','cache'):
   for v in ('A','F'):sample(v,work,mode,1)
   n=2
   for i in range(16):
    order=('A','F')if i%2==0 else ('F','A');r={v:sample(v,work,mode,n)for v in order};a,b=r['A'],r['F'];assert a[2:]==b[2:],(work,mode,i,a,b)
    out.writerow([mode,work,'A_F',i,'AB'if i%2==0 else 'BA',n,a[2],a[0],b[0],a[1],b[1],a[3],a[4],a[5]]);sys.stdout.flush()
finally:
 for q in proc.values():q.stdin.close()
 for q in proc.values():assert q.wait()==0
