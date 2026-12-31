#!/usr/bin/env python3
"""Verify actual source-count and workload contracts; no timing inference."""
from pathlib import Path
import sys,csv,re
d=Path(sys.argv[1]).resolve()
routes=('info_only','info_checked','step_pre','look_pre','mixed_pre','step_post','mixed_checked','stale_pre','stale_cached')
rows=[]
for cpu in (5,7):
 p=list(csv.DictReader((d/f'profile-cpu{cpu}.csv').open()))
 assert tuple(r['route'] for r in p)==routes and len(p)==9
 for r in p:
  assert int(r['ops'])==1000 and re.fullmatch('[0-9a-f]{16}',r['digest'])
  n=1000;i=0 if r['route']=='stale_cached' else n
  c=0 if r['route'].startswith('info_') else n
  s=n if r['route'].startswith('stale_') else 0;a=c-s
  expect={'java_info':i,'native_info':i,'java_control':c,'native_control':c,'accepted':a,'stale':s,'horizons':i+3*a+s,'owners':2*i+3*a+s,'keys':2*i+3*a+s,'entries':2*i+3*a+s}
  assert all(int(r[k])==v for k,v in expect.items()),r
 rows.append(p)
assert rows[0]==rows[1]
seen={}
for cpu in (5,7):
 p=list(csv.DictReader((d/f'host-cpu{cpu}.csv').open()))
 assert len(p)==9*18*2 and sorted(set(r['case'] for r in p))==sorted(routes)
 for r in p:
  n=8192;i=0 if r['case']=='stale_cached' else n
  c=0 if r['case'].startswith('info_') else n
  s=n if r['case'].startswith('stale_') else 0;a=c-s
  assert tuple(int(r[k])for k in ('operations','info','control','accepted','stale'))==(n,i,c,a,s)
  assert re.fullmatch('[0-9a-f]{16}',r['digest']) and int(r['cpu_ns'])>0 and int(r['wall_ns'])>0 and int(r['java_alloc_bytes'])>=0
  old=seen.setdefault(r['case'],r['digest']);assert old==r['digest']
print('PASS 18 actual P source-count rows + 648 A/F caller rows: exact route counts, native Info/control, horizon/owner/entry/first-key recurrence, cross-affinity digests')
