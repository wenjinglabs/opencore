#!/usr/bin/env python3
import subprocess,sys,csv
from pathlib import Path
p=Path(sys.argv[1]);cpu=sys.argv[2];mode=sys.argv[3] if len(sys.argv)>3 else 'time'
cases=[(f'p{n}_{kind}',w,256) for n,kind in [(1,'mixed'),(2,'sparse'),(3,'mixed'),(8,'mixed'),(8,'sparse'),(16,'mixed'),(64,'mixed'),(256,'mixed'),(257,'mixed')] for w in ('encode','reopen')]
cases += [(name,'encode',256) for name in ('p8_blocks16','p8_last_mismatch','p8_alternate_blocks','p256_blocks16')]
cases += [(name,w,8) for name in ('near','far','odd') for w in ('open','shift_commit','shift_cancel','teleport_commit')]+[('ui_exact','open',8)]
fields=['cpu_ns','wall_ns','sections','digest','allocs','reallocs','cumulative_requested','peak_requested','end_live','begin_live']
proc={v:subprocess.Popen(['taskset','-c',cpu,str(p/v/('alloc' if mode=='alloc' else 'bench'))],stdin=subprocess.PIPE,stdout=subprocess.PIPE,encoding='utf-8',bufsize=1) for v in ('C','D')}
def sample(v,name,w,n):
 q=proc[v];q.stdin.write(f'{name} {w} {n}\n');q.stdin.flush();row=q.stdout.readline().strip().split(',');assert len(row)==len(fields),(v,name,w,n,row,q.poll());return dict(zip(fields,row))
out=csv.writer(sys.stdout,lineterminator='\n')
try:
 if mode=='alloc':
  out.writerow(['case','work','variant','reps']+fields)
  for name,w,_ in cases:
   n=1
   vals=[sample(v,name,w,n) for v in ('C','D')]
   assert len({(r['sections'],r['digest']) for r in vals})==1
   for v,r in zip(('C','D'),vals):out.writerow([name,w,v,n]+[r[f] for f in fields]);sys.stdout.flush()
 else:
  out.writerow(['case','work','comparison','pair','order','repetitions','sections','a_cpu_ns','b_cpu_ns','a_wall_ns','b_wall_ns','exact_digest'])
  for name,w,n in cases:
   for v in ('C','D'):sample(v,name,w,2 if name.startswith('p') else 1)
   for b in ('D',):
    for i in range(16):
     order=('C',b) if i%2==0 else (b,'C');r={v:sample(v,name,w,n) for v in order};x,y=r['C'],r[b]
     assert (x['sections'],x['digest'])==(y['sections'],y['digest']),(name,w,i,x,y)
     out.writerow([name,w,f'C_{b}',i,'AB' if i%2==0 else 'BA',n,x['sections'],x['cpu_ns'],y['cpu_ns'],x['wall_ns'],y['wall_ns'],x['digest']]);sys.stdout.flush()
finally:
 for q in proc.values():q.stdin.close()
 for q in proc.values():assert q.wait()==0
