#!/usr/bin/env python3
"""Exact bounded report checker + matched route policy/cap/order observations."""
import argparse,collections,hashlib,importlib.util,json,sys
from pathlib import Path
R=Path(__file__).resolve().parent
BASE=R.parent/'original-scene-stress-3d'/'analyze.py'
if hashlib.sha256(BASE.read_bytes()).hexdigest()!='f8be922473e0397d89c821ff1ecb6693f4f287773b53e9ae313d10c1d760b8d0':
 raise SystemExit('stress analyzer pin mismatch')
spec=importlib.util.spec_from_file_location('frozen_stress_analyzer',BASE);base=importlib.util.module_from_spec(spec);spec.loader.exec_module(base)
req=base.require;ui=base.unsigned;exact=base.equal_int_fields;timing=base.timing
RCOUNT=base.FRAME_COUNT
MAX_FILE=1024*1024
POLICIES=[(1048576,'immediate'),(1048576,'stable3'),(524288,'immediate'),(524288,'stable3')]
END={'type':'end','pose_parity_ticks':3600,'frame_pose_parity':289,'admission_contract_attempts':39,'admission_contract_complete':33,'admission_contract_failed':6,'retirement_and_cap_checks':7,'status':'ok'}
def read(path):
 with path.open('rb') as f:raw=f.read(MAX_FILE+1)
 req(len(raw)<=MAX_FILE and raw.endswith(b'\n'))
 lines=raw.splitlines();req(len(lines)==4*(RCOUNT+1)+2)
 out=[]
 for line in lines:
  req(0<len(line)<=base.MAX_LINE)
  obj=json.loads(line,object_pairs_hook=base.obj,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite')))
  req(type(obj)is dict);out.append(obj)
 return out
def validate(path):
 records=read(path);md=records[0];order=md.get('order')
 req(type(order)is list and all(type(x)is int for x in order) and order in ([0,1,2,3],[3,2,1,0]))
 req(md=={'type':'metadata','schema':1,'order':order,'ticks_per_second':60,'draw_every_ticks':15,
          'logical_checkpoints_seconds':[15,30,60],'width':160,'height':120,'clock':'process_cpu_and_monotonic_wall_ns',
          'scope':'host_mesa_stable_admission_offscreen'})
 exact(md,{'schema':1,'ticks_per_second':60,'draw_every_ticks':15,'width':160,'height':120})
 req(all(type(x)is int for x in md['logical_checkpoints_seconds']))
 end=records[-1];req(end==END);exact(end,{k:v for k,v in END.items()if type(v)is int})
 result={};offset=1
 for idx in order:
  cap,policy=POLICIES[idx];rows=records[offset:offset+RCOUNT];offset+=RCOUNT
  summary=records[offset];offset+=1
  recent=collections.Counter();epoch_size=collections.Counter(x['epoch']for x in rows)
  transitions=collections.Counter();selection=[];same=[];cold=[];rapid=[];steady=[];hits=[]
  for seq,(x,(tick,epoch,revision))in enumerate(zip(rows,base.schedule()),1):
   req(set(x)==base.DRAW|{'policy'}and x['type']=='draw' and x['policy']==policy and x['mode']in ('cache','diagnostic'))
   exact(x,{'cap':cap,'tick':tick,'sequence':seq,'epoch':epoch,'revision':revision,'sections':18})
   req(0<=ui(x['draws'])<=18 and ui(x['hits'])+ui(x['rebuilds'])==18)
   ui(x['upload_bytes'],0,2*1024*1024)
   for n in ('cpu_ns','wall_ns'):ui(x[n],1,120_000_000_000)
   for n in ('rust_live_before','rust_live_after'):ui(x[n],0,32*1024*1024)
   if x['mode']=='diagnostic':req(x['hits']==0 and x['rebuilds']==18)
   if policy=='stable3' and recent[epoch]<3:req(x['mode']=='diagnostic')
   if recent[epoch]==0:cold.append(x)
   if recent[epoch]>=3:steady.append(x)
   recent[epoch]+=1
   if epoch_size[epoch]<=3:rapid.append(x)
   if x['hits']==18:hits.append(x)
   if seq==1:selection.append(x)
   else:
    p=rows[seq-2]
    if x['mode']!=p['mode']:
     transitions[p['mode']+'->'+x['mode']]+=1;selection.append(x)
    if x['epoch']==p['epoch'] and x['mode']==p['mode']:
     req(x['rust_live_after']==p['rust_live_after']and x['rust_live_before']==p['rust_live_after']);same.append(x)
  req(set(summary)==base.SUMMARY|{'policy'}and summary['type']=='summary'and summary['policy']==policy and summary['service_rust_close_exact']is True)
  exact(summary,dict(base.FIXED,cap=cap,hot_memory_checks=len(same)))
  for k in base.SUMMARY-{'type','service_rust_close_exact'}:ui(summary[k])
  for k in ('draws','hits','rebuilds','upload_bytes'):req(summary[k]==sum(x[k]for x in rows))
  for k in ('cpu_ns','wall_ns'):req(summary['draw_'+k]==sum(x[k]for x in rows))
  modes=collections.Counter(x['mode']for x in rows)
  req(summary['frames_cache']==modes['cache']and summary['frames_diagnostic']==modes['diagnostic'])
  req(summary['mode_selections']==len(selection)==1+sum(transitions.values()))
  req(modes['cache']>0 and modes['diagnostic']>0 if cap==1048576 else modes['cache']==0)
  req(summary['owner_peak']<=319668 and summary['owner_metadata_peak']<=2232 and summary['proof_peak']<=393216 and summary['proof_metadata']==8104)
  req(summary['cache_cpu_peak']<=524288 and summary['cache_gpu_peak']<=cap and summary['diagnostic_cpu_peak']<=393216 and summary['diagnostic_gpu_peak']<=786432 and summary['attachment_bytes']==160*120*16)
  req(summary['rust_ready_peak']==max(x['rust_live_after']for x in rows))
  req(summary['rust_draw_peak']>=max(max(x['rust_live_before'],x['rust_live_after'])for x in rows))
  req(summary['rust_ready_delta_peak']==summary['rust_ready_peak']-summary['rust_baseline']and summary['rust_draw_delta_peak']==summary['rust_draw_peak']-summary['rust_baseline'])
  result[idx]={'summary':summary,'mode_transitions':dict(transitions),'all':timing(rows),'epoch_cold':timing(cold),
               'rapid_epochs_le_3_completed_draws':timing(rapid),'steady_after_3_prior_completed_draws':timing(steady),
               'full_cache_hit_draws':timing(hits),'initial_or_changed_mode_draw':timing(selection),
               'same_epoch_same_mode_draw':timing(same),'checkpoints':{str(n):timing([x for x in rows if x['tick']<=n*60])for n in (15,30,60)}}
 req(offset==len(records)-1)
 return {'order':order,'runs':[result[i]for i in range(4)],'end':end}
def main():
 p=argparse.ArgumentParser();p.add_argument('forward',type=Path);p.add_argument('reverse',type=Path);a=p.parse_args()
 try:
  f,r=validate(a.forward),validate(a.reverse);req(f['order']==[0,1,2,3]and r['order']==[3,2,1,0])
  deterministic=base.SUMMARY-{'type','rust_baseline','rust_ready_peak','rust_draw_peak','rust_ready_delta_peak','rust_draw_delta_peak'}
  for x,y in zip(f['runs'],r['runs']):
   for k in deterministic:
    if not k.endswith('_ns'):req(x['summary'][k]==y['summary'][k])
   req(x['mode_transitions']==y['mode_transitions'])
  for order in (f,r):
   hi,hs,lo,ls=(x['summary']for x in order['runs'])
   for k in ('frames_cache','frames_diagnostic','mode_selections','draws','hits','rebuilds','upload_bytes'):req(lo[k]==ls[k])
   # Report observed differences, not a default/causal decision.
   req(hi['mode_selections']>hs['mode_selections'])
  print(json.dumps({'schema':1,'scope':'authored_host_mesa_optional_stable_admission','orders':[f,r]},indent=2,sort_keys=True))
 except (OSError,ValueError,TypeError,KeyError,OverflowError,UnicodeError) as exc:
  print('stable admission report rejected: '+type(exc).__name__,file=sys.stderr);return 2
 return 0
if __name__=='__main__':sys.exit(main())
