#!/usr/bin/env python3
"""Aggregate exact caller-separated actual indexed builds inside JNI draw."""
from pathlib import Path
import csv, sys
assert len(sys.argv)==4
log,trace,out=map(Path,sys.argv[1:]);rows=list(csv.DictReader(trace.open()));assert len(rows)==20
names=['mesh_builds','mesh_cpu_ns','emit_cpu_ns','air','unsupported','interior_solid','border_solid','known_faces','deferred_faces','occluded_faces','interior_all_same_raw','interior_all_opaque']
frame=None;stats={};ignored=0
sites=['cache.rs','diagnostic.rs','presenter.rs']
for l in log.read_text().splitlines():
 if l.startswith('FRAME_BEGIN,'):
  assert frame is None;_,p,label=l.split(',');frame=p,label;assert frame not in stats;stats[frame]={site:[0]*len(names)for site in sites}
 elif l.startswith('FRAME_END,'):
  assert tuple(l.split(',')[1:])==frame;frame=None
 elif l.startswith('MESH_PROFILE,'):
  _,site,*raw=l.split(',');vals=list(map(int,raw));assert site in sites and len(vals)==11 and vals[0]>=vals[1]>0 and sum(vals[2:6])==4096 and sum(vals[6:9])==6*sum(vals[4:6])and 0<=vals[9]<=vals[10]<=vals[4]
  if frame is None:ignored+=1;continue
  s=stats[frame][site];stats[frame][site]=[a+b for a,b in zip(s,[1]+vals)]
assert frame is None and len(stats)==20
result=[]
for r in rows:
 p,label=r['profile'],r['stage'];ss=stats[p,label];site='cache.rs'if p=='0'else 'diagnostic.rs';v=ss[site];assert v[0]==int(r['rebuilds']);assert 144*v[7]==int(r['receipt_upload_bytes'])
 assert not any(ss['diagnostic.rs'if p=='0'else 'cache.rs']);assert ss['presenter.rs'][0] in (0,18)
 for caller in [site,'presenter.rs']:
  result.append(dict(zip(['profile','stage','caller']+names,[p,label,caller,*ss[caller]])))
with out.open('x')as f:w=csv.DictWriter(f,fieldnames=list(result[0]));w.writeheader();w.writerows(result)
print('PASS exact selected .25 20 trace rows,',sum(r['mesh_builds']for r in result if r['caller']!='presenter.rs'),'actual renderer indexed mesh builds;',sum(r['mesh_builds']for r in result if r['caller']=='presenter.rs'),'separate existing presenter proof builds; excluded',ignored,'outside-frame builds; counts after measured mesh only')
