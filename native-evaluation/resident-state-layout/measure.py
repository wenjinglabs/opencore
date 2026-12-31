#!/usr/bin/env python3
"""Balanced no allocator-counting actual state/owner timings."""
import csv,sys,subprocess,random
from pathlib import Path
cpu,groups,reps=map(int,sys.argv[1:4]);a,b,out=map(Path,sys.argv[4:7])
assert groups>=2 and groups%2==0 and 1<=reps<=8
cases=['builtin-new','original-registry-new','extension256-new','pack-new','builtin-canonical','builtin-roundtrip','readonly-open','editable-open','finite-open','readonly-commit','editable-commit','editable-abort']
rng=random.Random(20270101)
with out.open('x',newline='')as f:
 w=csv.DictWriter(f,['cpu','group','order','arm','mode','sample','work','cpu_ns','wall_ns','digest']);w.writeheader();f.flush()
 for g in range(groups):
  order='AB'if g%2==0 else'BA';seq=cases.copy();rng.shuffle(seq)
  for c in seq:
   rows={}
   for k in order:
    r=subprocess.run(['taskset','-c',str(cpu),str((a if k=='A'else b).resolve()),c,str(reps)],text=True,capture_output=True,check=True)
    v=list(csv.DictReader(r.stdout.splitlines()));assert len(v)==reps;rows[k]=v
    for i,x in enumerate(v):
     assert x['mode']==c and int(x['sample'])==i and min(int(x[n])for n in ('work','cpu_ns','wall_ns'))>0
     w.writerow(dict(cpu=cpu,group=g,order=order,arm=k,**x))
    f.flush()
   for x,y in zip(rows['A'],rows['B']):assert all(x[q]==y[q]for q in ('mode','sample','work','digest'))
   print(f'CPU{cpu} {g+1}/{groups} {order} {c}',flush=True)
