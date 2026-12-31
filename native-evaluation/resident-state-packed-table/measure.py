#!/usr/bin/env python3
"""Balanced actual three-path registry and owner timing, no allocation override."""
import csv,sys,subprocess,random,itertools
from pathlib import Path
cpu,groups,reps=int(sys.argv[1]),int(sys.argv[2]),int(sys.argv[3])
paths=dict(zip('ABC',map(Path,sys.argv[4:7])));out=Path(sys.argv[7]);assert groups%6==0 and groups>=6 and 1<=reps<=8
cases=['builtin-new','original-registry-new','extension256-new','pack-new','builtin-canonical','builtin-roundtrip','readonly-open','editable-open','finite-open','readonly-commit','editable-commit','editable-abort']
orders=[''.join(x)for x in itertools.permutations('ABC')]
rng=random.Random(20270102)
with out.open('x',newline='')as f:
 w=csv.DictWriter(f,['cpu','group','order','arm','mode','sample','work','cpu_ns','wall_ns','digest']);w.writeheader();f.flush()
 for g in range(groups):
  order=orders[g%6];seq=cases.copy();rng.shuffle(seq)
  for c in seq:
   rows={}
   for k in order:
    r=subprocess.run(['taskset','-c',str(cpu),str(paths[k].resolve()),c,str(reps)],text=True,capture_output=True,check=True)
    v=list(csv.DictReader(r.stdout.splitlines()));assert len(v)==reps;rows[k]=v
    for i,x in enumerate(v):
     assert x['mode']==c and int(x['sample'])==i and min(int(x[n])for n in ('work','cpu_ns','wall_ns'))>0
     w.writerow(dict(cpu=cpu,group=g,order=order,arm=k,**x))
    f.flush()
   for x,y,z in zip(rows['A'],rows['B'],rows['C']):assert all(x[q]==y[q]==z[q]for q in ('mode','sample','work','digest'))
   print(f'CPU{cpu} {g+1}/{groups} {order} {c}',flush=True)
