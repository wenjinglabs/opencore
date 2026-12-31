#!/usr/bin/env python3
import csv,subprocess,sys,os
from pathlib import Path
p=Path(sys.argv[1]).resolve();cpu=sys.argv[2];routes=('info_only','info_checked','step_pre','look_pre','mixed_pre','step_post','mixed_checked','stale_pre','stale_cached')
env=os.environ|{'EGL_PLATFORM':'surfaceless','LIBGL_ALWAYS_SOFTWARE':'1','LP_NUM_THREADS':'2','MESA_SHADER_CACHE_DISABLE':'true'}
procs={}
for v in 'AF':
 o=p/v/'host';fixtures=p/v/f'bench-fixtures-{cpu}';fixtures.mkdir()
 procs[v]=subprocess.Popen(['taskset','-c',cpu,'java','-XX:-UsePerfData','-Xcheck:jni','-ea','-Xms128m','-Xmx256m',f'-Djava.library.path={o}', '-cp',str(o/'classes'),'io.opencore.voxelpreview.AuthorityJniBench','bench',str(fixtures)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,encoding='utf-8',bufsize=1,env=env)
def sample(v,name,n):
 q=procs[v];q.stdin.write(f'{name} {n}\n');q.stdin.flush();row=q.stdout.readline().strip().split(',');assert len(row)==9,(v,name,n,row,q.poll())
 assert int(row[4])==n and int(row[0])>0 and int(row[1])>0 and int(row[2])>=0
 return row
out=csv.writer(sys.stdout,lineterminator='\n');out.writerow(['case','group','order','variant','operations','cpu_ns','wall_ns','java_alloc_bytes','digest','info','control','accepted','stale'])
try:
 for k,name in enumerate(routes):
  for v in 'AF':sample(v,name,2048)
  for j in range(18):
   order='AF' if (j+k)%2==0 else 'FA';r={v:sample(v,name,8192)for v in order}
   assert len({(x[3],*x[4:])for x in r.values()})==1,(name,j,r)
   for v in order:
    c,w,m,d,n,i,co,a,s=r[v];out.writerow([name,j,order,v,n,c,w,m,d,i,co,a,s])
   sys.stdout.flush()
finally:
 for q in procs.values():q.stdin.close()
 for q in procs.values():assert q.wait()==0
