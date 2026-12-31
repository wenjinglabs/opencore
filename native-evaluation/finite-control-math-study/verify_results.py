#!/usr/bin/env python3
import csv,sys
from pathlib import Path
r=Path(sys.argv[1])
def data(p):return {x['route']:x for x in csv.DictReader(p.open())}
p=data(r/'profile-cpu5.csv')
for v in 'AZN':
 lines=(r/f'verify-{v}.txt').read_text().splitlines()
 raw={x.split(',')[1]:x.split(',')[2:]for x in lines if x.startswith('ACTUAL,')}
 assert set(raw)==set(p) and len(raw)==12 and sum(x.startswith('PASS ')for x in lines)==1
 alloc=data(r/f'alloc-{v}.csv');assert set(alloc)==set(p)
 for case,x in raw.items():
  y=p[case];z=alloc[case]
  assert x==[y['ops'],y['digest']] and z['ops']==y['ops'] and z['digest']==y['digest'],(v,case)
  assert all(int(z[k])==0 for k in ['allocs','reallocs','frees','cumulative_requested','net_requested','peak_requested'])
assert (r/'verify-A.txt').read_text()==(r/'verify-Z.txt').read_text()==(r/'verify-N.txt').read_text()
print('PASS exact 36 actual route digest and 36 allocator rows; profile/control state equal all3, zero allocation calls/bytes, exact oracle summary')
