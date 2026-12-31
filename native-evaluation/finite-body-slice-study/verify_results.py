#!/usr/bin/env python3
import csv,sys
from pathlib import Path
r=Path(sys.argv[1])
def data(p):return {x['route']:x for x in csv.DictReader(p.open())}
a,b=data(r/'profile-cpu5.csv'),data(r/'profile-cpu7.csv')
assert len(a)==len(b)==7 and set(a)==set(b)
fields=['ops','boxes','same','same_multi_reads','same_cells','other_cells','cells','contact','hit','outside','empty','unboxed','digest']
lookups={v:data(r/f'counts-{v}.csv')for v in 'ABC'};alloc={v:data(r/f'alloc-{v}.csv')for v in 'ABC'}
for case,x in a.items():
 y=b[case]
 for k in fields:assert x[k]==y[k],(case,k)
 for z in (x,y):
  n=int(z['boxes']);same=int(z['same']);assert 0<=int(z['same_multi_reads'])<=same<=n
  assert int(z['cells'])==int(z['same_cells'])+int(z['other_cells'])
  assert int(z['contact'])<=n and int(z['hit'])<=n and int(z['outside'])+int(z['empty'])<=n
  assert int(z['box_cpu_ns'])<=int(z['total_cpu_ns']) and int(z['box_wall_ns'])<=int(z['total_wall_ns'])
 assert int(x['outside'])==int(x['empty'])==int(x['unboxed'])==0
 aa,bb,cc=[lookups[v][case]for v in 'ABC']
 for z in (aa,bb,cc):assert z['ops']==x['ops']and z['digest']==x['digest']and int(z['misses'])==0
 assert int(aa['actual_raw_cell_reads'])==int(aa['committed_section_lookups'])==int(x['cells'])
 assert int(bb['actual_raw_cell_reads'])==int(x['cells'])
 assert int(bb['committed_section_lookups'])==int(x['other_cells'])+int(x['same'])
 assert int(cc['committed_section_lookups'])<=int(cc['actual_raw_cell_reads'])
 for v in 'ABC':
  z=alloc[v][case];assert z['ops']==x['ops']and z['digest']==x['digest']
  assert all(int(z[k])==0 for k in ['allocs','reallocs','frees','cumulative_requested','net_requested','peak_requested'])
print("PASS exact14 P records and21 count/alloc rows each, A original cells=lookups, B exact reads and one per same-section box, C pure grouped work; zero allocations")
