#!/usr/bin/env python3
import csv,sys
from pathlib import Path
r=Path(sys.argv[1])
def data(p):return {x['route']:x for x in csv.DictReader(p.open())}
prior=data(Path(__file__).resolve().parent.parent/'finite-control-math-study/results/profile-cpu5.csv')
for v in 'AQ':
 lines=(r/f'verify-{v}.txt').read_text().splitlines()
 raw={x.split(',')[1]:x.split(',')[2:]for x in lines if x.startswith('ACTUAL,')}
 assert set(raw)==set(prior) and len(raw)==12 and sum(x.startswith('PASS ')for x in lines)==1
 alloc=data(r/f'alloc-{v}.csv');assert set(alloc)==set(prior)
 for case,x in raw.items():
  y=prior[case];z=alloc[case]
  assert x==[y['ops'],y['digest']] and z['ops']==y['ops'] and z['digest']==y['digest']
  assert all(int(z[k])==0 for k in ['allocs','reallocs','frees','cumulative_requested','net_requested','peak_requested'])
assert (r/'verify-A.txt').read_text()==(r/'verify-Q.txt').read_text()
assert (r/'camera-A.txt').read_text()==(r/'camera-Q.txt').read_text() and (r/'camera-A.txt').read_text().startswith('PASS ')
print('PASS exact24 current/pinned actual route digest and24 allocator rows; zero allocations, camera and whole replay summaries identical')
