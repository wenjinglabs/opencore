#!/usr/bin/env python3
import csv,statistics as s,math,pathlib,sys
p=pathlib.Path(__file__).resolve().parent
files=[pathlib.Path(x) for x in sys.argv[1:]] or [p/'results/bench6.csv',p/'results/bench7.csv']
print('file,case,A_cpu_median_us,B_cpu_median_us,paired_cpu_change_pct,B_wins_of_16,A_wall_median_us,B_wall_median_us,paired_wall_change_pct,A_cpu_batch_p90_us,B_cpu_batch_p90_us,edits,delta_backing')
for file in files:
 rows=list(csv.DictReader(file.open()));assert len(rows)==48
 cases=list(dict.fromkeys(r['case'] for r in rows));assert cases==['movement','edit_legacy_step','edit_ray_only']
 for case in cases:
  g=[r for r in rows if r['case']==case];assert len(g)==16
  assert all(int(r['pair'])==i and r['order']==('AB' if i%2==0 else 'BA') for i,r in enumerate(g))
  for k in ['steps','edits','delta_backing','digest']:assert len({r[k] for r in g})==1
  assert int(g[0]['edits'])==(0 if case=='movement' else int(g[0]['steps']))
  def t(m):return [[int(r[a+'_'+m+'_ns'])/(1000*int(r['steps'])) for r in g] for a in ('a','b')]
  a,b=t('cpu');c,d=t('wall');assert min(a+b+c+d)>0
  med=s.median;p90=lambda t:sorted(t)[math.ceil(len(t)*.9)-1];ratio=lambda a,b:(med([y/x for x,y in zip(a,b)])-1)*100
  print(f'{file.name},{case},{med(a):.4f},{med(b):.4f},{ratio(a,b):.1f},{sum(y<x for x,y in zip(a,b))},{med(c):.4f},{med(d):.4f},{ratio(c,d):.1f},{p90(a):.4f},{p90(b):.4f},{g[0]["edits"]},{g[0]["delta_backing"]}')
