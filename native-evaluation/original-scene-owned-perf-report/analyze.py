#!/usr/bin/env python3
"""Strict bounded privacy-preserving offline checker; not runtime attestation."""
import argparse,json,sys
from pathlib import Path
MAX_FILE=128*1024
BASE={'schema_version','kind','status','requested_accepted_swaps','operation_limit','window_limit_ns'}
OK=BASE|{'render_profile','buffer_width','buffer_height','clock','window_wall_ns','window_owner_thread_cpu_ns',
         'successful_operations','accepted_swaps','distinct_source_fronts','draw_operations','cache_draws','diagnostic_draws',
         'step_operations','look_operations','jump_operations','draw_upload_bytes','accepted_color_read_write_logical_bytes','timing','named_bytes'}
REASONS={'start_proof','scope_revoked','wrong_thread','stale_chain','operation_kind','ticket','native_status','receipt','owner_delivery','clock','deadline','operation_cap','incomplete'}
TYPES=['controlled_actual_transition_clocks','synthetic_max_repeat_receipts','actual_owned_host_profile0','actual_owned_host_profile1','actual_pause_before_delivery','actual_stale_outer_result','actual_newer_swap_before_seal','actual_duplicate_ack_before_seal','actual_failed_swap_window']
GROUPS=['all','draw','present_default','step','look','jump']
SERIES={'samples','sum_ns','p50_nearest_rank_ns','p95_nearest_rank_ns','p99_nearest_rank_ns','max_ns'}
def req(v):
 if not v:raise ValueError('invalid owned EGL local report')
def ui(x,lo=0,hi=(1<<63)-1):
 req(type(x)is int and lo<=x<=hi);return x
def obj(pairs):
 x={}
 for k,v in pairs:req(k not in x);x[k]=v
 return x
def read(path):
 with path.open('rb')as f:b=f.read(MAX_FILE+1)
 req(len(b)<=MAX_FILE and b.endswith(b'\n'));lines=b.splitlines();req(len(lines)==10)
 out=[]
 for line in lines:
  req(0<len(line)<=16384)
  v=json.loads(line,object_pairs_hook=obj,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite')))
  req(type(v)is dict);out.append(v)
 return out
def metric(x,n):
 req(type(x)is dict)
 req(set(x)==(SERIES if n else {'samples'}));req(ui(x['samples'])==n)
 if n:
  for k in SERIES:ui(x[k])
  a,b,c,m=(x[k]for k in ('p50_nearest_rank_ns','p95_nearest_rank_ns','p99_nearest_rank_ns','max_ns'))
  req(0<=a<=b<=c<=m<=x['sum_ns']<=n*m)
  # A sorted nonnegative integer series with reported nearest-rank
  # anchors must have this exact feasible sum interval. Equal ranks
  # must carry equal values, even when a short series collapses ranks.
  points={n:m}
  for k,p in (('p50_nearest_rank_ns',50),('p95_nearest_rank_ns',95),('p99_nearest_rank_ns',99)):
   rank=(p*n+99)//100;v=x[k]
   if rank in points:req(v==points[rank])
   points[rank]=v
  lo=hi=prev_pos=prev_value=0
  for pos,v in sorted(points.items()):
   req(pos>prev_pos and v>=prev_value)
   lo+=(pos-prev_pos-1)*prev_value+v
   hi+=(pos-prev_pos)*v
   prev_pos,prev_value=pos,v
  req(lo<=x['sum_ns']<=hi)
 return x.get('sum_ns',0)
def validate_report(r):
 req(type(r)is dict and BASE<=set(r))
 req(ui(r['schema_version'])==1 and r['kind']=='owned_egl_operation_window')
 goal=ui(r['requested_accepted_swaps'],1,256);ops=ui(r['operation_limit'],goal,1024);deadline=ui(r['window_limit_ns'],1,120_000_000_000)
 if r['status']=='invalid':
  req(set(r)==BASE|{'reason'}and type(r['reason'])is str and r['reason'] in REASONS);return
 req(r['status']=='ok' and set(r)==OK and r['clock']=='monotonic_wall_and_owner_thread_cpu_ns')
 profile=ui(r['render_profile'],0,1);w=ui(r['buffer_width'],1,512);h=ui(r['buffer_height'],1,512)
 wall=ui(r['window_wall_ns'],0,deadline);cpu=ui(r['window_owner_thread_cpu_ns'])
 n=ui(r['successful_operations'],goal,ops);accepted=ui(r['accepted_swaps'],1,goal);req(accepted==goal)
 draws=ui(r['draw_operations'],0,n);req(ui(r['cache_draws'])+ui(r['diagnostic_draws'])==draws and (profile==0 or r['cache_draws']==0))
 req(ui(r['distinct_source_fronts'],1,accepted)<=draws+1)
 steps,looks,jumps=(ui(r[k],0,n)for k in ('step_operations','look_operations','jump_operations'))
 req(n==accepted+draws+steps+looks+jumps)
 req(ui(r['draw_upload_bytes'],0,draws*18*393216)%24==0)
 req(ui(r['accepted_color_read_write_logical_bytes'])==accepted*w*h*8)
 t=r['timing'];req(type(t)is dict and set(t)==set(GROUPS)|{'description'}and t['description']=='successful_owner_operations_only')
 totals=[]
 for name,count in zip(GROUPS,(n,draws,accepted,steps,looks,jumps)):
  g=t[name];req(type(g)is dict and set(g)=={'wall','owner_thread_cpu'})
  totals.append((metric(g['wall'],count),metric(g['owner_thread_cpu'],count)))
 req(totals[0]==tuple(sum(x[i]for x in totals[1:])for i in range(2)))
 for clock in ('wall','owner_thread_cpu'):
  req(t['all'][clock]['max_ns']==max(t[g][clock]['max_ns']for g in GROUPS[1:]if t[g][clock]['samples']>0))
 req(totals[0][0]<=wall and totals[0][1]<=cpu)
 # No CPU<=wall assumption: independent monotonic clocks can differ in
 # precision; exact actual command CPU/window CPU ordering is enforced.
 named=r['named_bytes'];req(type(named)is dict and set(named)=={'sampled_current_max','native_lifetime_peaks_observed'})
 cur=named['sampled_current_max'];life=named['native_lifetime_peaks_observed']
 req(type(cur)is dict and set(cur)=={'description','owner_reserved','owner_resident','owner_metadata','renderer_cpu','renderer_logical_gpu','private_attachments_logical'})
 req(cur['description']=='before_and_after_info_observations')
 req(type(life)is dict and set(life)=={'description','owner_reserved','owner_metadata','proof_scratch','proof_inline_metadata','cache_cpu','cache_logical_gpu','diagnostic_cpu','diagnostic_logical_gpu'})
 req(life['description']=='may_predate_window')
 for block in (cur,life):
  for k,v in block.items():
   if k!='description':ui(v)
 req(cur['owner_reserved']==cur['owner_resident']==147456 and 1<=cur['owner_metadata']<=1024*1024 and cur['private_attachments_logical']==w*h*16)
 req(cur['owner_reserved']<=life['owner_reserved']<=319668 and cur['owner_metadata']<=life['owner_metadata']<=1024*1024)
 req(0<=life['proof_scratch']<=393216 and 1<=life['proof_inline_metadata']<=65536)
 req(life['cache_cpu']<=(0 if profile else 524288)and life['cache_logical_gpu']<=(0 if profile else 2097152))
 req(life['diagnostic_cpu']<=393216 and life['diagnostic_logical_gpu']<=786432)
 req(cur['renderer_cpu']<=max(life['cache_cpu'],life['diagnostic_cpu'])and cur['renderer_logical_gpu']<=max(life['cache_logical_gpu'],life['diagnostic_logical_gpu']))
def metric_fixture(values):
 if not values:return {'samples':0}
 a=sorted(values);n=len(a);return {'samples':n,'sum_ns':sum(a),
  'p50_nearest_rank_ns':a[(50*n+99)//100-1],'p95_nearest_rank_ns':a[(95*n+99)//100-1],
  'p99_nearest_rank_ns':a[(99*n+99)//100-1],'max_ns':a[-1]}
def verify_timing_fixture(r,kindlist,wall,cpu):
 for g in GROUPS:
  indexes=[i for i,k in enumerate(kindlist)if g=='all'or k==g]
  req(r['timing'][g]['wall']==metric_fixture([wall[i]for i in indexes]))
  req(r['timing'][g]['owner_thread_cpu']==metric_fixture([cpu[i]for i in indexes]))
def validate(path):
 rows=read(path);actual=[]
 for row,name in zip(rows,TYPES):
  req(set(row)=={'type','report'}and row['type']==name);r=row['report'];validate_report(r)
  if name==TYPES[0]:
   seq=['step','look','jump','draw','present_default','present_default','step','draw','present_default']
   req(r['status']=='ok'and r['window_wall_ns']==468 and r['window_owner_thread_cpu_ns']==144 and r['distinct_source_fronts']==2)
   verify_timing_fixture(r,seq,[10*i for i in range(1,10)],[3*i for i in range(1,10)])
  elif name==TYPES[1]:
   req(r['status']=='ok'and r['accepted_swaps']==256 and r['distinct_source_fronts']==1 and r['draw_operations']==0)
   verify_timing_fixture(r,['present_default']*256,list(range(1,257)),[i//2 for i in range(1,257)])
  elif name==TYPES[2]or name==TYPES[3]:
   req(r['status']=='ok' and r['render_profile']==int(name[-1]) and r['accepted_swaps']==36 and r['distinct_source_fronts']==30
       and r['successful_operations']==103 and r['draw_operations']==30 and r['step_operations']==30 and r['look_operations']==4 and r['jump_operations']==3)
   actual.append(r)
  else:
   req(r['status']=='invalid' and r['reason']==dict(zip(TYPES[4:],('scope_revoked','owner_delivery','stale_chain','receipt','native_status')))[name])
 end=rows[-1];req(set(end)=={'type','status','checks','invalid_cases'}and end['type']=='end'and end['status']=='ok');ui(end['checks'],1000,100000);req(ui(end['invalid_cases'])==35)
 return {'schema_version':1,'scope':'authored_host_owned_egl_operation_gate','actual_windows':actual,
         'deterministic_clock_fixtures':2,'actual_invalid_windows':5,'invalid_cases':end['invalid_cases'],'checked_predicates':end['checks']}
def main():
 p=argparse.ArgumentParser();p.add_argument('report',type=Path);a=p.parse_args()
 try:print(json.dumps(validate(a.report),indent=2,sort_keys=True))
 except (OSError,ValueError,TypeError,KeyError,OverflowError,UnicodeError)as e:print('owned local report rejected: '+type(e).__name__,file=sys.stderr);return 2
 return 0
if __name__=='__main__':sys.exit(main())
