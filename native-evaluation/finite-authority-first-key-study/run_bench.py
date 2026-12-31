#!/usr/bin/env python3
import csv,subprocess,sys,itertools
from pathlib import Path
p=Path(sys.argv[1]);cpu=sys.argv[2]
cases=[(n,30000,'motion') for n in ('idle','square','wall_jump','mixed','seam','edited','look_only','zero_dt_jump','diagonal','fractional','nonfinite','alternating')]+[(n,200000,'authority')for n in ('horizon_only','stale_step')]
procs={v:subprocess.Popen(['taskset','-c',cpu,str(p/v/'auth_bench')],stdin=subprocess.PIPE,stdout=subprocess.PIPE,encoding='utf-8',bufsize=1) for v in ('A','F')}
def sample(v,name,n):
 q=procs[v];q.stdin.write(f'{name} {n}\n');q.stdin.flush();row=q.stdout.readline().strip().split(',');assert len(row)==4,(v,name,n,row,q.poll());return row
out=csv.writer(sys.stdout,lineterminator='\n');out.writerow(['case','work','group','order','variant','operations','cpu_ns','wall_ns','digest'])
try:
 orders=list(itertools.permutations(('A','F')))
 for k,(name,n,work) in enumerate(cases):
  for v in ('A','F'):sample(v,name,1000)
  for j in range(18):
   order=orders[(j+k)%2];r={v:sample(v,name,n)for v in order};assert len({(x[2],x[3])for x in r.values()})==1 and all(int(x[3])==n for x in r.values())
   for v in order:out.writerow([name,work,j,''.join(order),v,n,r[v][0],r[v][1],r[v][2]])
   sys.stdout.flush()
finally:
 for q in procs.values():q.stdin.close()
 for q in procs.values():assert q.wait()==0
