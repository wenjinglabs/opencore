#!/usr/bin/env python3
import csv,statistics as s,pathlib,sys
base=pathlib.Path(__file__).resolve().parent
files=[pathlib.Path(p) for p in sys.argv[1:]] or sorted((base/'results').glob('*-bench*.csv'))
print('file,case,median_A_us_build,median_B_us_build,paired_cpu_change_pct,B_wins_of_16')
for path in files:
 r=list(csv.DictReader(path.open()))
 expected=160 if 'adaptive' in path.name else 128;assert len(r)==expected
 for k in dict.fromkeys(x['case'] for x in r):
  g=[x for x in r if x['case']==k];assert len(g)==16
  assert all(int(x['pair'])==i and x['order']==('AB' if i%2==0 else 'BA') and x['a_capacity']==x['b_capacity'] for i,x in enumerate(g))
  assert len({x['digest'] for x in g})==1 and len({x['vertices'] for x in g})==1
  a=[int(x['a_cpu_ns'])/(int(x['builds'])*1000) for x in g];b=[int(x['b_cpu_ns'])/(int(x['builds'])*1000) for x in g]
  print(f'{path.name},{k},{s.median(a):.2f},{s.median(b):.2f},{(s.median([y/x for x,y in zip(a,b)])-1)*100:.1f},{sum(y<x for x,y in zip(a,b))}')
