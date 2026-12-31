#!/usr/bin/env python3
"""Independent exact raw row, pairing, work and timing summary verification."""
from pathlib import Path
from fractions import Fraction as Q
import csv,statistics as S,sys
p=Path(sys.argv[1]);keys={'proof-far':12,'draw-far-diag':12,'draw-warm-cache':32,'proof-edit':128,'draw-edit-cache':24,'draw-edit-diag':24}
expected={(cpu,r,m)for cpu in (1,8)for r,ms in [('ro',('proof-far','draw-far-diag','draw-warm-cache')),('ed',('proof-edit','draw-edit-cache','draw-edit-diag','draw-warm-cache'))]for m in ms}
found=set();digests={};all_rows=all_groups=proof_edit_rows=draw_rows=0;live_different=0
def nearest(a,pct):
 a=sorted(a);return a[(len(a)*pct+99)//100-1]
def value(r,k):return int(r[k])
def close(got,want):assert abs(float(got)-float(want))<=max(1e-10,abs(float(want))*1e-12),(got,want)
for d in sorted(p.glob('bench-*/')):
 raw=list(csv.DictReader((d/'raw.csv').open()));sums=list(csv.DictReader((d/'summary.csv').open()))
 all_rows+=len(raw);all_groups+=sum(int(x['pairs'])for x in sums)
 for s in sums:
  k=(int(s['cpu']),s['route'],s['mode']);assert k in expected and k not in found;found.add(k);cpu,r,mode=k
  rows=[v for v in raw if (int(v['cpu']),v['route'],v['mode'])==k]
  n=keys[mode];assert len(rows)==2*8*n and int(s['pairs'])==8 and int(s['ops_per_arm'])==8*n
  if mode=='proof-edit':proof_edit_rows+=len(rows)
  if mode.startswith('draw-'):draw_rows+=len(rows)
  assert len({v['digest']for v in rows})==1
  q=rows[0]['digest'];assert len(q)==16
  if (r,mode)in digests:assert digests[r,mode]==q
  else:digests[r,mode]=q
  groups={};a=[];b=[]
  for i in range(8):
   z=[v for v in rows if int(v['pair'])==i];order='AB'if i%2==0 else'BA'
   assert len(z)==2*n and all(v['order']==order for v in z)
   assert [v['arm']for v in z]==[order[0]]*n+[order[1]]*n
   x=[v for v in z if v['arm']=='A'];y=[v for v in z if v['arm']=='B']
   assert [int(v['frame'])for v in x]==list(range(n))==[int(v['frame'])for v in y]
   for u,v in zip(x,y):
    for field in ['alloc','realloc','requested_extra','proof_peak','proof_bytes','draws','hits','rebuilds','upload_bytes','selected','digest']:assert u[field]==v[field],(k,field)
    live_different+=u['requested_live']!=v['requested_live']
    if mode.startswith('proof-'):assert (u['alloc'],u['realloc'],u['requested_extra'])==('1','0','393216')
    if mode=='draw-warm-cache':assert (u['hits'],u['rebuilds'],u['upload_bytes'],u['alloc'],u['realloc'])==('18','0','0','0','0')
   groups[i]=(x,y);a.extend(x);b.extend(y)
  for metric in ['thread_ns','process_ns','wall_ns']:
   ratios=[Q(sum(value(v,metric)for v in y),sum(value(u,metric)for u in x))for x,y in groups.values()]
   assert all(v>0 for v in ratios)
   close(s[metric+'_paired_median_ratio'],S.median(ratios));close(s[metric+'_paired_p90_ratio'],nearest(ratios,90));assert int(s[metric+'_wins'])==sum(v<1 for v in ratios)
   for name,z in [('A',a),('B',b)]:
    vals=[value(v,metric)for v in z];close(s[metric+'_op_median_'+name],S.median(vals));assert int(s[metric+'_op_p95_'+name])==nearest(vals,95)
  for metric in ['alloc','realloc','draws','hits','rebuilds','upload_bytes']:
   for name,z in [('A',a),('B',b)]:assert int(s[metric+'_sum_'+name])==sum(value(v,metric)for v in z)
  for metric in ['requested_extra','requested_live','proof_peak']:
   for name,z in [('A',a),('B',b)]:assert int(s[metric+'_peak_'+name])==max(value(v,metric)for v in z)
 assert len(raw)==sum(int(s['ops_per_arm'])*2 for s in sums)
assert found==expected
assert all_groups==112 and all_rows==8448 and proof_edit_rows==4096 and draw_rows==3968
print('PASS independent exact raw',all_groups,'AB/BA pairs',all_rows,'operation/frame rows, actual changed proof-only',proof_edit_rows,'rows, completed pbuffer',draw_rows,'rows, full deterministic work/digest/alloc/caps parity and exact summaries; paired requested-live differing frame rows',live_different)
