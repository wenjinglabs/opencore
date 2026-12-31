#!/usr/bin/env python3
"""Balanced AB/BA real guarded filesystem and durable-operation samples."""
import csv,sys,subprocess,random,time
from pathlib import Path
from statistics import median
cpu,groups,repeat=int(sys.argv[1]),int(sys.argv[2]),int(sys.argv[3])
a,b,output=map(Path,sys.argv[4:7]);mode=sys.argv[7]
assert groups>=2 and groups%2==0 and 1<=repeat<=8 and mode in ('counted','plain')
cases=[(kind,op,n if op!='save-edit' or n<16384 else 16383)
 for kind in ('swd2','nwp2') for n in (2,4096,16384)
 for op in ('load','open','save-noop','save-edit')]
if len(sys.argv)==9:
 assert sys.argv[8]=='io'
 # Smaller block-backed fsync/load slice; report separately from tmpfs.
 cases=[c for c in cases if c[1] in ('load','save-edit') and c[2]>=4096]
else:assert len(sys.argv)==8
out=output.resolve()
if out.exists():raise SystemExit('refuse overwrite raw output')
out.parent.mkdir(parents=True,exist_ok=True)
rng=random.Random(0x174A)
header=['cpu','instrument','group','order','arm','kind','mode','entries','sample','cpu_ns','wall_ns',
'alloc_count','alloc_requested','peak_requested','large_count','large_requested','exact_delta_size_count','wire_bytes',
'delta_revision','generation','changed','slate','sha256']
with out.open('x',newline='')as f:
 w=csv.DictWriter(f,header);w.writeheader();f.flush()
 for g in range(groups):
  order='AB' if g%2==0 else 'BA'
  seq=cases.copy();rng.shuffle(seq)
  for kind,op,n in seq:
   arms={}
   for code in order:
    exe=a if code=='A'else b
    result=subprocess.run(['taskset','-c',str(cpu),str(exe.resolve()),kind,op,str(n),str(repeat)],
        capture_output=True,text=True,check=True)
    rows=list(csv.DictReader(result.stdout.splitlines()));assert len(rows)==repeat
    for i,r in enumerate(rows):
     assert (r['kind'],r['mode'],int(r['entries']),int(r['sample']))==(kind,op,n,i)
     assert min(int(r[x])for x in ('cpu_ns','wall_ns','wire_bytes','delta_revision','generation'))>0
     if mode=='plain':assert all(int(r[x])==0 for x in header[11:17])
     w.writerow(dict(cpu=cpu,instrument=mode,group=g,order=order,arm=code,**r))
    arms[code]=rows;f.flush()
   for x,y in zip(arms['A'],arms['B']):
    assert all(x[k]==y[k]for k in ('kind','mode','entries','sample','wire_bytes','delta_revision','generation','changed','slate','sha256'))
    if mode=='counted':
     assert int(y['alloc_count'])<int(x['alloc_count']) and int(y['alloc_requested'])<int(x['alloc_requested'])
     assert int(y['peak_requested'])<=int(x['peak_requested'])
   print(f'{mode} cpu{cpu} group {g+1}/{groups} {order} {kind} {op} {n}: CPU ratio {median(int(x["cpu_ns"])for x in arms["B"])/median(int(x["cpu_ns"])for x in arms["A"]):.3f}',flush=True)
