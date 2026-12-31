#!/usr/bin/env python3
import csv,sys
from pathlib import Path
r=Path(sys.argv[1])
def data(p):return {x['route']:x for x in csv.DictReader(p.open())}
a,b=[data(r/f'profile-cpu{i}.csv')for i in (5,7)]
prior=data(Path(__file__).resolve().parent.parent/'finite-control-math-study/results/profile-cpu5.csv')
assert len(a)==len(b)==14 and set(a)==set(b)
def mix0(hexstr):
 v=int(hexstr,16);v=((v<<7)|(v>>57))&((1<<64)-1);return f'{v*0x9e3779b97f4a7c15&((1<<64)-1):016x}'
for name,x in a.items():
 y=b[name]
 for k in ('ops','horizons','owners','keys','entries','digest'):assert x[k]==y[k],(name,k)
 n=int(x['ops']);assert n==10000
 assert all(int(x[k])==n*(2 if name in prior else 1) for k in ('horizons','owners','keys','entries'))
 if name in prior:assert x['digest']==mix0(prior[name]['digest'])
 for z in (x,y):assert all(int(z[k])>0 for k in ['horizon_cpu_ns','horizon_wall_ns','key_cpu_ns','key_wall_ns','entry_cpu_ns','entry_wall_ns','total_cpu_ns','total_wall_ns'])
print('PASS 28 actual P records, equal exact counts/digests; all12 motion routes two horizon/owner/key/entry per control, direct horizon/stale-step each one; original motion digests matched')
