#!/usr/bin/env python3
"""Strict aggregate and independent generation-schedule verification, host QA only."""
import argparse,json,sys
from pathlib import Path
SIZES=[(160,120),(127,95),(160,120),(64,64),(160,120),(256,128)]
N=3600
MAX_FILE=128*1024
GEN_KEYS={'type','profile','generation','width','height','complete_draws','accepted_swaps','requests','blit_attempts','swap_attempts','refused','cache_draws','diagnostic_draws','pending','staged','total','owner_reserved_peak','owner_metadata_peak','proof_peak','cache_cpu_peak','cache_gpu_peak','diagnostic_cpu_peak','diagnostic_gpu_peak','attachment_bytes'}
ROUTE_KEYS={'type','profile','logical_ticks','turns','jumps','climbs','shifts','teleports','generations','resizes','pending_resizes','draws','swaps','exact_color_depth_frames','exact_pixel_positions','accepted_surface_pixel_positions','logical_rgba_read_write_bytes','stale_callbacks','invalid_refusals','foreign_surface_refusals','cache_draws','diagnostic_draws','owner_reserved_peak','owner_metadata_peak','proof_peak','cache_cpu_peak','cache_gpu_peak','diagnostic_cpu_peak','diagnostic_gpu_peak','attachment_peak','draw_wall_ns','swap_wall_ns','resize_wall_ns'}
META={'type':'metadata','schema':1,'scope':'host_jni_owned_egl_pbuffer_not_display','logical_ticks_per_second':60,'same_size_exact_pixel_check':[160,120]}
END={'type':'end','status':'ok','pose_parity_ticks':3600,'actual_error_retirements':2,'held_reply_timeout_no_takeover':1}
def req(v):
 if not v:raise ValueError('invalid authored host JNI lifecycle report')
def ui(x,lo=0,hi=(1<<63)-1):
 req(type(x)is int and lo<=x<=hi);return x
def exact(r,d):
 for k,v in d.items():req(ui(r[k])==v)
def obj(pairs):
 r={}
 for k,v in pairs:req(k not in r);r[k]=v
 return r
def read(path):
 with path.open('rb')as f:raw=f.read(MAX_FILE+1)
 req(len(raw)<=MAX_FILE and raw.endswith(b'\n'));lines=raw.splitlines();req(len(lines)==64)
 out=[]
 for line in lines:
  req(0<len(line)<=4096)
  x=json.loads(line,object_pairs_hook=obj,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite')))
  req(type(x)is dict);out.append(x)
 return out
def schedule():
 # Independent count of explicit accepted complete draws, actual
 # resize-before-new-draw ownership, and hostile default refusals.
 out=[];n=1;refused=0;generation=1
 def save(pending):
  w,h=SIZES[(generation-1)%len(SIZES)];out.append({'generation':generation,'width':w,'height':h,
    'complete_draws':n,'accepted_swaps':n,'requests':n+refused,'blit_attempts':n,'swap_attempts':n,'refused':refused,
    'pending':int(pending),'staged':int(pending),'total':18 if pending else 0,'attachment_bytes':w*h*16})
 for tick in range(1,N+1):
  seg,k=divmod(tick-1,600)
  pending=k==0 and seg>0
  if pending or (k>0 and k%120==0):
   save(pending);generation+=1;n=1;refused=0 # new actual current old/ready scene after resize
  if k in (340,360,380,400):n+=2
  if tick%30==0:
   n+=1
   if k==599:refused+=3;n+=1 # restored leased surface, new accepted frame
 save(False)
 req(len(out)==30)
 return out
def validate(path):
 rs=read(path);req(rs[0]==META);ui(rs[0]['schema']);ui(rs[0]['logical_ticks_per_second'])
 req(all(type(x)is int for x in rs[0]['same_size_exact_pixel_check']))
 end=rs[-1];req(set(end)==set(END)|{'checks'}and all(end[k]==v for k,v in END.items()))
 exact(end,{k:v for k,v in END.items()if type(v)is int});ui(end['checks'],1_000_000,10_000_000)
 out=[];offset=1;schedule_rows=schedule()
 for profile in (0,1):
  gens=rs[offset:offset+30];offset+=30;r=rs[offset];offset+=1
  for g,e in zip(gens,schedule_rows):
   req(set(g)==GEN_KEYS and g['type']=='generation');exact(g,dict(e,profile=profile))
   for k in GEN_KEYS-{'type'}:ui(g[k])
   req(g['cache_draws']+g['diagnostic_draws']==g['complete_draws']);req(g['cache_draws']==0 if profile==1 else g['cache_draws']>=0)
   req(g['owner_reserved_peak']<=319668 and g['owner_metadata_peak']<=2232 and g['proof_peak']<=393216)
   req(g['cache_cpu_peak']<=(0 if profile else 524288)and g['cache_gpu_peak']<=(0 if profile else 2097152))
   req(g['diagnostic_cpu_peak']<=393216 and g['diagnostic_gpu_peak']<=786432)
  req(set(r)==ROUTE_KEYS and r['type']=='route')
  for k in ROUTE_KEYS-{'type'}:ui(r[k])
  draws=sum(g['complete_draws']for g in gens);exact_frames=sum(g['complete_draws']for g in gens if (g['width'],g['height'])==(160,120))
  pixels=sum(g['accepted_swaps']*g['width']*g['height']for g in gens)
  exact(r,{'profile':profile,'logical_ticks':3600,'turns':42,'jumps':66,'climbs':6,'shifts':48,'teleports':5,'generations':30,'resizes':29,
           'pending_resizes':sum(g['pending']for g in gens),'draws':draws,'swaps':draws,'exact_color_depth_frames':exact_frames,
           'exact_pixel_positions':exact_frames*160*120,'accepted_surface_pixel_positions':pixels,'logical_rgba_read_write_bytes':8*pixels,
           'stale_callbacks':29*7+5,'invalid_refusals':89,'foreign_surface_refusals':sum(g['refused']for g in gens),
           'cache_draws':sum(g['cache_draws']for g in gens),'diagnostic_draws':sum(g['diagnostic_draws']for g in gens),'attachment_peak':max(g['attachment_bytes']for g in gens)})
  for k in ('owner_reserved_peak','owner_metadata_peak','proof_peak','cache_cpu_peak','cache_gpu_peak','diagnostic_cpu_peak','diagnostic_gpu_peak'):
   req(r[k]==max(g[k]for g in gens))
  for k in ('draw_wall_ns','swap_wall_ns','resize_wall_ns'):ui(r[k],1,240_000_000_000)
  out.append(r)
 req(offset==len(rs)-1)
 for k in ROUTE_KEYS-{'type','profile','cache_draws','diagnostic_draws','cache_cpu_peak','cache_gpu_peak','diagnostic_cpu_peak','diagnostic_gpu_peak','draw_wall_ns','swap_wall_ns','resize_wall_ns'}:req(out[0][k]==out[1][k])
 return {'schema':1,'scope':META['scope'],'exact_generation_records':60,'routes':out,'end':end}
def main():
 p=argparse.ArgumentParser();p.add_argument('report',type=Path);a=p.parse_args()
 try:print(json.dumps(validate(a.report),sort_keys=True,indent=2))
 except (OSError,ValueError,TypeError,KeyError,OverflowError,UnicodeError)as exc:print('lifecycle report rejected: '+type(exc).__name__,file=sys.stderr);return 2
 return 0
if __name__=='__main__':sys.exit(main())
