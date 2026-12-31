#!/usr/bin/env python3
import csv,sys
from pathlib import Path
r=Path(sys.argv[1])
def data(p):return {x['route']:x for x in csv.DictReader(p.open())}
a,d=[data(r/f'counts-{v}.csv')for v in 'AE']
aa,ad=[data(r/f'alloc-{v}.csv')for v in 'AE']
assert len(a)==len(d)==len(aa)==len(ad)==7 and set(a)==set(d)==set(aa)==set(ad)
for case,x in a.items():
 y=d[case]
 assert x['ops']==y['ops']=='10000' and x['digest']==y['digest']
 assert int(x['actual_raw_cell_reads'])==int(x['committed_section_lookups']) and int(x['misses'])==int(y['misses'])==0
 assert int(y['committed_section_lookups'])<=int(y['actual_raw_cell_reads'])
 for z in (aa[case],ad[case]):
  assert z['ops']==x['ops'] and z['digest']==x['digest']
  assert all(int(z[k])==0 for k in ['allocs','reallocs','frees','cumulative_requested','net_requested','peak_requested'])
print('PASS all14 current count and14 allocator rows exact control state/digest; zero allocations; E current-section lookup≤read')
