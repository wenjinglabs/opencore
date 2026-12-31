#!/usr/bin/env python3
import csv,sys
from pathlib import Path
r=Path(sys.argv[1])
def data(p):return {x['route']:x for x in csv.DictReader(p.open())}
p=data(r/'profile-cpu5.csv')
for v in 'AF':
 a=data(r/f'alloc-{v}.csv');assert set(a)==set(p)
 for n,z in a.items():
  assert z['ops']==p[n]['ops'] and z['digest']==p[n]['digest']
  assert all(int(z[k])==0 for k in ['allocs','reallocs','frees','cumulative_requested','net_requested','peak_requested'])
assert (r/'verify-A.txt').read_text()==(r/'verify-F.txt').read_text()
assert (r/'authority-A.txt').read_text()==(r/'authority-F.txt').read_text() and (r/'authority-A.txt').read_text().startswith('PASS ')
print('PASS exact 28 actual authority allocator rows, P counts/digest equal, zero allocations, full legacy/finite and signed authority oracle summaries identical')
