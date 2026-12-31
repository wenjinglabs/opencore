#!/usr/bin/env python3
"""Strict bounded analyzer of the authored sustained Mesa stress sample stream."""
import argparse,collections,json,sys
from pathlib import Path
CAPS=(1048576,524288)
N=3600
SEG=600
W,H=160,120
MAX_FILE=512*1024
MAX_LINE=4096
FRAME_COUNT=289
FIXED={'ticks':N,'turns':36,'jumps':66,'climbs':6,'shifts':48,'teleports':5,'invalid':78,
       'pending_checks':30,'stale_checks':53,'exact_cells':3981312,'exact_pixels':5548800}
DRAW={'type','cap','tick','sequence','epoch','revision','mode','sections','draws','hits','rebuilds','upload_bytes','cpu_ns','wall_ns','rust_live_before','rust_live_after'}
SUMMARY=set(FIXED)|{'type','cap','hot_memory_checks','frames_cache','frames_diagnostic','mode_selections','draws','hits','rebuilds','upload_bytes','step_cpu_ns','step_wall_ns','turn_cpu_ns','turn_wall_ns','transition_cpu_ns','transition_wall_ns','draw_cpu_ns','draw_wall_ns','owner_peak','owner_metadata_peak','proof_peak','proof_metadata','cache_cpu_peak','cache_gpu_peak','diagnostic_cpu_peak','diagnostic_gpu_peak','attachment_bytes','rust_baseline','rust_ready_peak','rust_draw_peak','rust_ready_delta_peak','rust_draw_delta_peak','service_rust_close_exact'}
def require(v):
 if not v:raise ValueError('invalid authored stress report')
def obj(pairs):
 r={}
 for k,v in pairs:
  require(k not in r);r[k]=v
 return r
def unsigned(v,lo=0,hi=2**63-1):
 require(type(v) is int and lo<=v<=hi)
 return v
def equal_int_fields(r,values):
 for k,v in values.items():
  require(unsigned(r[k])==v)
def schedule():
 epoch=rev=1;out=[(0,epoch,rev)]
 for t in range(1,N+1):
  seg,k=divmod(t-1,SEG)
  if k==0:
   if seg:epoch+=1;rev+=1
   rev+=1 # exact normalizing look call
  if k in (340,360,380,400):
   for _ in range(2):epoch+=1;rev+=1;out.append((t,epoch,rev))
  if k>=420 and k%30==0:rev+=1
  rev+=1 # exactly one actual movement/jump step
  if t%15==0:out.append((t,epoch,rev))
 require(len(out)==FRAME_COUNT and epoch==54)
 return out
def read(path):
 with path.open('rb') as f:raw=f.read(MAX_FILE+1)
 require(len(raw)<=MAX_FILE and raw.endswith(b'\n'))
 lines=raw.splitlines();require(len(lines)==2*FRAME_COUNT+4)
 out=[]
 for line in lines:
  require(0<len(line)<=MAX_LINE)
  value=json.loads(line,object_pairs_hook=obj,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite')))
  require(type(value) is dict);out.append(value)
 return out
def timing(rs):
 if not rs:return {'frames':0}
 def view(name):
  a=sorted(r[name] for r in rs)
  return {'sum_ns':sum(a),'p50_nearest_rank_ns':a[(len(a)+1)//2-1],'p95_nearest_rank_ns':a[(95*len(a)+99)//100-1],'max_ns':a[-1]}
 return {'frames':len(rs),'cpu':view('cpu_ns'),'wall':view('wall_ns')}
def validate(path):
 records=read(path);m=records[0];order=m.get('policy_order')
 require(type(order) is list and len(order)==2 and all(type(x)is int for x in order)and tuple(order) in (CAPS,CAPS[::-1]))
 require(m=={'type':'metadata','schema':1,'policy_order':order,'ticks_per_second':60,'draw_every_ticks':15,'logical_checkpoints_seconds':[15,30,60],'width':W,'height':H,'clock':'process_cpu_and_monotonic_wall_ns','scope':'host_mesa_offscreen_not_displayed_fps'})
 equal_int_fields(m,{'schema':1,'ticks_per_second':60,'draw_every_ticks':15,'width':W,'height':H})
 require(all(type(x)is int for x in m['logical_checkpoints_seconds']))
 end=records[-1];require(end=={'type':'end','pose_parity_ticks':N,'frame_pose_parity':FRAME_COUNT,'retirement_and_cap_checks':7,'status':'ok'})
 equal_int_fields(end,{'pose_parity_ticks':N,'frame_pose_parity':FRAME_COUNT,'retirement_and_cap_checks':7})
 offset=1;policies=[]
 for cap in order:
  rows=records[offset:offset+FRAME_COUNT];offset+=FRAME_COUNT
  summary=records[offset];offset+=1
  changed=[];same_epoch=[];mode_changes=collections.Counter()
  for seq,(r,(tick,epoch,rev))in enumerate(zip(rows,schedule()),1):
   require(set(r)==DRAW and r['type']=='draw' and r['mode'] in ('cache','diagnostic'))
   equal_int_fields(r,{'cap':cap,'tick':tick,'epoch':epoch,'revision':rev,'sequence':seq,'sections':18})
   require(0<=unsigned(r['draws'])<=18 and unsigned(r['hits'])+unsigned(r['rebuilds'])==18)
   unsigned(r['upload_bytes'],0,2*1024*1024)
   for k in ('cpu_ns','wall_ns'):unsigned(r[k],1,120_000_000_000)
   for k in ('rust_live_before','rust_live_after'):unsigned(r[k],0,32*1024*1024)
   if r['mode']=='diagnostic':require(r['hits']==0 and r['rebuilds']==18)
   if seq==1:changed.append(r)
   else:
    p=rows[seq-2]
    if r['mode']!=p['mode']:
     mode_changes[p['mode']+'->'+r['mode']]+=1;changed.append(r)
    if r['epoch']==p['epoch'] and r['mode']==p['mode']:
     require(r['rust_live_after']==p['rust_live_after'] and r['rust_live_before']==p['rust_live_after']);same_epoch.append(r)
  require(set(summary)==SUMMARY and summary['type']=='summary'and summary['service_rust_close_exact']is True)
  equal_int_fields(summary,dict(FIXED,cap=cap,hot_memory_checks=len(same_epoch)))
  for k in SUMMARY-{'type','service_rust_close_exact'}:unsigned(summary[k])
  for k in ('draws','hits','rebuilds','upload_bytes'):
   require(summary[k]==sum(r[k]for r in rows))
  for k in ('cpu_ns','wall_ns'):require(summary['draw_'+k]==sum(r[k]for r in rows))
  mode_counts=collections.Counter(r['mode']for r in rows)
  require(summary['frames_cache']==mode_counts['cache'] and summary['frames_diagnostic']==mode_counts['diagnostic'])
  require(summary['mode_selections']==len(changed)==sum(mode_changes.values())+1)
  require(mode_counts['cache']>0 and mode_counts['diagnostic']>0 if cap==CAPS[0] else mode_counts['cache']==0)
  require(summary['owner_peak']<=319668 and summary['owner_metadata_peak']<=2232)
  require(summary['proof_peak']<=393216 and summary['proof_metadata']==8104)
  require(summary['cache_cpu_peak']<=524288 and summary['cache_gpu_peak']<=cap)
  require(summary['diagnostic_cpu_peak']<=393216 and summary['diagnostic_gpu_peak']<=786432 and summary['attachment_bytes']==W*H*16)
  require(summary['rust_ready_peak']==max(r['rust_live_after']for r in rows))
  require(summary['rust_draw_peak']>=max(max(r['rust_live_before'],r['rust_live_after'])for r in rows))
  require(summary['rust_ready_delta_peak']==summary['rust_ready_peak']-summary['rust_baseline'])
  require(summary['rust_draw_delta_peak']==summary['rust_draw_peak']-summary['rust_baseline'])
  policies.append({'summary':summary,'mode_transitions':dict(mode_changes),'initial_or_changed_mode_selections':len(changed),
                   'all':timing(rows),'cache':timing([r for r in rows if r['mode']=='cache']),
                   'diagnostic':timing([r for r in rows if r['mode']=='diagnostic']),
                   'initial_or_changed_mode_draw':timing(changed),'same_epoch_same_mode_draw':timing(same_epoch),
                   'checkpoints':{str(sec):timing([r for r in rows if r['tick']<=sec*60])for sec in (15,30,60)}})
 require(offset==len(records)-1)
 return {'policy_order':order,'policies':policies,'end':end}
def main():
 p=argparse.ArgumentParser();p.add_argument('high_first',type=Path);p.add_argument('low_first',type=Path);a=p.parse_args()
 try:
  x,y=validate(a.high_first),validate(a.low_first)
  require(tuple(x['policy_order'])==CAPS and tuple(y['policy_order'])==CAPS[::-1])
  # Exact deterministic work/memory counters must remain order-independent.
  for i,j in ((0,1),(1,0)):
   a,b=x['policies'][i],y['policies'][j]
   for k in SUMMARY-{'type','rust_baseline','rust_draw_peak','rust_ready_peak','rust_ready_delta_peak','rust_draw_delta_peak'}:
    if not k.endswith('_ns'):require(a['summary'][k]==b['summary'][k])
   require(a['mode_transitions']==b['mode_transitions'])
  print(json.dumps({'scope':'authored_host_mesa_offscreen_stress','schema':1,'orders':[x,y]},indent=2,sort_keys=True))
 except (OSError,ValueError,TypeError,KeyError,OverflowError,UnicodeError) as exc:
  print('stress report rejected: '+type(exc).__name__,file=sys.stderr);return 2
 return 0
if __name__=='__main__':sys.exit(main())
