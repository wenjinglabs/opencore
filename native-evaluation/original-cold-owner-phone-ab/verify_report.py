#!/usr/bin/env python3
"""Local, fail-closed diagnostic parser; not a device attestation or upload."""
import argparse,json,math,sys,statistics,hashlib,os,stat
from pathlib import Path
p=argparse.ArgumentParser()
p.add_argument('report',type=Path)
p.add_argument('reference',type=Path)
p.add_argument('--android',action='store_true',help='require self-reported Android ARM64 target; NOT an attestation')
a=p.parse_args()
# Exact expected oracle/reference bytes from trusted frozen host proof.
# Not a signature or attestation. No arbitrary caller reference override.
EXPECTED_REFERENCE_SHA256='0f3b7aec9c6a6c9beef1a7111dbcddc6c5d6bed9af61e067f01812d3733281ee'
def req(x):
 if not x:raise ValueError('incomplete, foreign, inconsistent or out-of-scope cold-owner report')
def uint(x):return type(x)==int and 0<=x<=2**64-1
def num(x):return uint(x) and x>0
def integer_map(x,names):req(type(x)==dict and set(x)==set(names) and all(uint(y)for y in x.values()))
def exact(a,b):
 if type(a)!=type(b):return False
 if type(a)==dict:return set(a)==set(b) and all(exact(a[k],b[k]) for k in a)
 if type(a)==list:return len(a)==len(b) and all(exact(x,y)for x,y in zip(a,b))
 return a==b
def read_json(path,limit,expected_sha=None):
 # Explicit POSIX final-component nofollow, nonblocking regular file,
 # reject size/metadata changes. Trusted caller chooses parent path.
 req(all(hasattr(os,k) for k in ('O_NOFOLLOW','O_NONBLOCK','O_CLOEXEC')))
 fd=os.open(path,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK|os.O_CLOEXEC)
 try:
  before=os.fstat(fd);req(stat.S_ISREG(before.st_mode) and 0<before.st_size<=limit)
  raw=bytearray()
  while len(raw)<=limit:
   chunk=os.read(fd,min(8192,limit+1-len(raw)))
   if not chunk:break
   raw.extend(chunk)
  after=os.fstat(fd);after_path=os.stat(path,follow_symlinks=False)
  stamp=lambda x:(x.st_dev,x.st_ino,x.st_mode,x.st_size,x.st_mtime_ns,x.st_ctime_ns)
  req(stamp(before)==stamp(after)==stamp(after_path) and len(raw)==before.st_size and len(raw)<=limit)
 finally:os.close(fd)
 if expected_sha is not None:req(hashlib.sha256(raw).hexdigest()==expected_sha)
 def strict(pairs):
  d={}
  for k,v in pairs:req(k not in d);d[k]=v
  return d
 return json.loads(raw,object_pairs_hook=strict,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite')))
sys.excepthook=lambda *_:print("REFUSED invalid, incomplete, foreign or inconsistent cold-owner diagnostic",file=sys.stderr)
ref=read_json(a.reference,64*1024,EXPECTED_REFERENCE_SHA256);obj=read_json(a.report,66*1024);thermal=None
if 'native_report' in obj:
 req(set(obj)=={'local_only','thermal_status_start','thermal_status_end','thermal_observation','physical_temperature_celsius','native_report'})
 req(obj['local_only'] is True and obj['physical_temperature_celsius'] is None)
 t,u=obj['thermal_status_start'],obj['thermal_status_end']
 req(t is None or type(t)==int and 0<=t<3);req(u is None or type(u)==int and 0<=u<=6)
 status='unavailable'if t is None or u is None else 'same_reported_status'if t==u and u<3 else 'changed_or_severe'
 req(obj['thermal_observation']==status);thermal=status;obj=obj['native_report']
fields={'report_schema_version','scope','source_identity','arch','os','profile','mode','scope_policy','clock','baseline_scene_source','composed_recipe','affinity_policy','owner_open_scope','transition_scope','thermal_start','thermal_end','workloads','elapsed_wall_ms','report_valid','rendered_frames','network'}
req(set(obj)==fields and type(obj['report_schema_version'])==int and obj['report_schema_version']==1 and obj['scope']=='original_read_only_cold_owner_ab')
req(obj['source_identity']==ref['source_identity'] and obj['baseline_scene_source']==ref['baseline_scene_source'] and obj['composed_recipe']==ref['composed_recipe'])
req(obj['report_valid'] is True and type(obj['rendered_frames'])==int and obj['rendered_frames']==0 and obj['network'] is False and num(obj['elapsed_wall_ms']))
req(obj['scope_policy']=='one_shared_engine_exclusive_sequential'and obj['affinity_policy']=='caller_os_not_set_by_bench'and obj['owner_open_scope']=='warm_process_new_resident_owner'and obj['transition_scope']=='prepared_owner_then_complete_begin_stage_commit_or_cancel')
req(obj['thermal_start'] is None and obj['thermal_end'] is None)
req((obj['arch'],obj['os']) in [('x86_64','linux'),('aarch64','android')])
if a.android:req((obj['arch'],obj['os'])==('aarch64','android'))
profile=obj['profile'];mode=obj['mode'];req(profile in ('quick','full') and mode in ('timed','allocation_only'))
req(obj['clock']==('thread_cpu_ns_and_monotonic_wall_ns'if mode=='timed'else 'none_requested_backing_only'))
work=ref['full'];order=[x['id']for x in work]if profile=='full'else ['ui_exact_open','near_shift_commit','near_shift_cancel','far_open','far_teleport_commit'];expected={x['id']:x for x in work}
req([x['id']for x in obj['workloads']]==order)
pair_count=0;results=[];timed_wall_total=0
for x in obj['workloads']:
 y=expected[x['id']];req(set(x)==set(y)|({'operations_per_sample','pairs'}if mode=='timed'else {'allocation'}))
 # Exact architecture-independent semantic/wire oracle and logical bytes.
 # Physical Rust object layout metadata compared within the native run, not presumed across architectures.
 for k in y:
  if k!='owner_memory':req(exact(x[k],y[k]))
 m=x['owner_memory'];n=y['owner_memory'];integer_map(m,n)
 for k in n:
  if k not in ('metadata_bytes','peak_metadata_bytes'):req(exact(m[k],n[k]))
 req(0<m['metadata_bytes']<=m['peak_metadata_bytes']<=1024*1024)
 req(x['oracle_ok']is True)
 if mode=='timed':
  reps=2 if profile=='quick'else 3;cnt=4 if profile=='quick'else 12;req(exact(x['operations_per_sample'],reps))
  pairs=x['pairs'];req(len(pairs)==cnt)
  ac,fc,aw,fw=[],[],[],[]
  for i,z in enumerate(pairs):
   req(set(z)=={'order','a_cpu_ns','f_cpu_ns','a_wall_ns','f_wall_ns','sections'}and z['order']==('AF'if i%2==0 else 'FA')and exact(z['sections'],x['sections_per_operation']*reps))
   req(all(num(z[k])for k in ('a_cpu_ns','f_cpu_ns','a_wall_ns','f_wall_ns')))
   timed_wall_total+=z['a_wall_ns']+z['f_wall_ns']
   ac.append(z['a_cpu_ns']/reps);fc.append(z['f_cpu_ns']/reps);aw.append(z['a_wall_ns']/reps);fw.append(z['f_wall_ns']/reps)
  rank=lambda xs:sorted(xs)[math.ceil(.95*len(xs))-1]
  results.append((x['id'],statistics.median(ac),statistics.median(fc),rank(ac),rank(fc),statistics.median(aw),statistics.median(fw),rank(aw),rank(fw)));pair_count+=cnt
 else:
  q=x['allocation'];req(set(q)=={'a','f'})
  al=['allocs','reallocs','cumulative_requested_bytes','peak_requested_bytes','begin_live_requested_bytes','end_live_requested_bytes']
  aa,ff=q['a'],q['f'];integer_map(aa,al);integer_map(ff,al)
  b=x['named_requested_backing']
  req(aa['allocs']-ff['allocs']==b['scope_wire_count'] and aa['cumulative_requested_bytes']-ff['cumulative_requested_bytes']==b['cumulative_a_duplicate_checked_wire_bytes'])
  for k in ('reallocs','begin_live_requested_bytes','end_live_requested_bytes'):req(aa[k]==ff[k])
  req(aa['peak_requested_bytes']>=ff['peak_requested_bytes']>=max(ff['begin_live_requested_bytes'],ff['end_live_requested_bytes']))
# Disjoint timed serial intervals must fit whole-run wall time; native elapsed
# is truncated to integer milliseconds. CPU need not be <= wall per sample
# because exact clock read boundaries differ slightly. Not attestation.
if mode=='timed':req(timed_wall_total<=obj['elapsed_wall_ms']*1_000_000+999_999)
# Only emit human-visible timing after all oracle, bounds, structure and pairs pass.
print(f"PASS source-matched self-reported {obj['arch']}/{obj['os']} {profile} {mode}; {len(order)} workloads; {pair_count} balanced pairs; thermal={thermal or 'unavailable'}; no attestation or scene/FPS claim")
if mode=='timed':
 print("id,a_cpu_median_ns,f_cpu_median_ns,a_cpu_p95_ns,f_cpu_p95_ns,a_wall_median_ns,f_wall_median_ns,a_wall_p95_ns,f_wall_p95_ns")
 for r in results:print(','.join([r[0],*[f'{v:.3f}'for v in r[1:]]]))
