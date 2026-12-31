#!/usr/bin/env python3
"""Check balanced deterministic exact-work pairs; summarize microbenchmark only."""
import csv,statistics,math,pathlib,sys
p=pathlib.Path(__file__).resolve().parent
files=[pathlib.Path(x) for x in sys.argv[1:]] or sorted((p/'results').glob('*bench*.csv'))
print('file,case,cpu_A_median_us_build,cpu_B_median_us_build,paired_cpu_change_pct,B_wins_of_16,wall_A_median_us_build,wall_B_median_us_build,wall_paired_change_pct,cpu_batch_p90_A_us,cpu_batch_p90_B_us,vertices,capacity,class_bytes')
for f in files:
 r=list(csv.DictReader(f.open()));assert len(r)==112
 for case in dict.fromkeys(x['case'] for x in r):
  g=[x for x in r if x['case']==case];assert len(g)==16
  assert all(int(x['pair'])==i and x['order']==('AB' if i%2==0 else 'BA') and x['a_capacity']==x['b_capacity'] for i,x in enumerate(g))
  for k in ['iterations','vertices','a_capacity','b_capacity','class_bytes','digest']:assert len({x[k] for x in g})==1
  def times(m):return [[int(x[k+'_'+m+'_ns'])/(1000*int(x['iterations'])) for x in g] for k in ('a','b')]
  a,b=times('cpu');c,d=times('wall');assert min(a+b+c+d)>0
  med=statistics.median;p90=lambda t:sorted(t)[math.ceil(len(t)*.90)-1]
  ratio=lambda a,b:(med([y/x for x,y in zip(a,b)])-1)*100
  print(f'{f.name},{case},{med(a):.2f},{med(b):.2f},{ratio(a,b):.1f},{sum(y<x for x,y in zip(a,b))},{med(c):.2f},{med(d):.2f},{ratio(c,d):.1f},{p90(a):.2f},{p90(b):.2f},{g[0]["vertices"]},{g[0]["a_capacity"]},{g[0]["class_bytes"]}')
