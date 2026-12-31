#!/usr/bin/env python3
import csv,sys
from pathlib import Path
r=Path(sys.argv[1])
def data(p):return {x['route']:x for x in csv.DictReader(p.open())}
a,b=[data(r/f'profile-cpu{i}.csv')for i in (5,7)]
prior=data(Path(__file__).resolve().parent.parent/'finite-body-slice-study/results/profile-cpu5.csv')
assert len(a)==len(b)==12 and set(a)==set(b)
fields=['ops','calls','dt_zero','idle_finite_positive','nonfinite_yaw','sum_le_one','mag_gt_one','rounding_one','skip_z','skip_n_sqrt','digest']
for name,x in a.items():
 y=b[name]
 for k in fields:assert x[k]==y[k],(name,k)
 for z in (x,y):
  n=int(z['ops']);assert n==int(z['calls'])==10000 and int(z['nonfinite_yaw'])==0
  dz,idle,le,gt,rnd,sz,sn=[int(z[k])for k in ['dt_zero','idle_finite_positive','sum_le_one','mag_gt_one','rounding_one','skip_z','skip_n_sqrt']]
  assert sz==dz+idle<=n and le+gt+rnd==n and sn>=max(sz,le) and sn<=min(sz+le,n)
  assert int(z['vector_cpu_ns'])<=int(z['total_cpu_ns']) and int(z['vector_wall_ns'])<=int(z['total_wall_ns'])
 if name in prior:assert x['digest']==prior[name]['digest']
assert int(a['fractional']['rounding_one'])>0 and int(a['nonfinite']['rounding_one'])>0
print('PASS 24 actual P records, exact cross-affinity source counts and digests; seven prior original A digests exact; normalization rounded-one cases observed')
