#!/usr/bin/env python3
import csv,subprocess,sys,os
from pathlib import Path
p=Path(sys.argv[1]).resolve();host=Path(sys.argv[2]).resolve();cpu=sys.argv[3]
cases=('raw_info','checked_raw','checked_native','mixed_native','route_mixed')
env=os.environ|{'EGL_PLATFORM':'surfaceless','LIBGL_ALWAYS_SOFTWARE':'1','LP_NUM_THREADS':'2','MESA_SHADER_CACHE_DISABLE':'true'}
procs={}
for v in 'AB':
 f=p/v/f'bench-{cpu}';f.mkdir()
 procs[v]=subprocess.Popen(['taskset','-c',cpu,'java','-XX:-UsePerfData','-Xcheck:jni','-ea','-Xms128m','-Xmx256m',f'-Djava.library.path={host}','-cp',str(p/v/'classes')+':'+str(host/'classes'),'io.opencore.voxelpreview.InfoAllocationBench','bench',str(f)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,encoding='utf-8',bufsize=1,env=env)
def sample(v,c,n):
 q=procs[v];q.stdin.write(f'{c} {n}\n');q.stdin.flush()
 r=q.stdout.readline().strip().split(',');assert len(r)==9,(v,c,n,r,q.poll())
 assert int(r[0])>0 and int(r[1])>0 and int(r[2])>=0 and int(r[4])==n
 i=0 if c=='checked_raw' else n;pa=0 if c=='raw_info' else n;co=n if c in ('mixed_native','route_mixed') else 0
 assert tuple(map(int,r[5:]))==(i,pa,co,co),(c,r)
 return r
o=csv.writer(sys.stdout,lineterminator='\n');o.writerow(['case','group','order','variant','operations','cpu_ns','wall_ns','java_alloc_bytes','digest','info','parse','control','accepted'])
try:
 for k,c in enumerate(cases):
  n=2048 if c=='route_mixed' else 8192
  for v in 'AB':sample(v,c,n//4)
  for j in range(18):
   order='AB' if (j+k)%2==0 else 'BA';r={v:sample(v,c,n)for v in order}
   assert r['A'][3:]==r['B'][3:],(c,j,r)
   for v in order:
    cr,wa,al,di,op,ii,pa,co,ac=r[v];o.writerow([c,j,order,v,op,cr,wa,al,di,ii,pa,co,ac])
   sys.stdout.flush()
finally:
 for q in procs.values():q.stdin.close()
 for q in procs.values():assert q.wait()==0
