#!/usr/bin/env python3
"""Exercise actual native C transport on Linux (same Rust source as APK). No HTTP or device."""
from pathlib import Path
import ctypes,collections,json,sys
MASKMAX=511
ids=['topk_shuffled','topk_descending','topk_ascending','topk_late_break','topk_runs','topk_early_break','topk_small_random','topk_wide_shuffled','topk_wide_descending']
def demand(x,msg):
 if not x:raise ValueError(msg)
def digest(it):
 m=(1<<64)-1;h=0x8ca3f84de127b965
 for v in it:h=(((((h<<11)|(h>>53))&m)*0x9e3779b185ebca87)&m)^(v&m)
 return f'{h:016x}'
from functools import lru_cache
@lru_cache(None)
def inv(n,k,wide):
 arr=[]
 for i in range(n):
  x,z=i%128-64,i//128-64
  mask=tuple(1<<(i%64) if j==(i//64)%4 else 0 for j in range(4)) if wide else (1<<(i%24),)
  arr.append((x*x+z*z,x,z)+mask)
 return digest(v for t in sorted(arr)[:k] for v in t)
so=ctypes.CDLL(str(Path(sys.argv[1]).resolve()));run=so.opencore_bench_run_configured;release=so.opencore_bench_free
run.argtypes=[ctypes.c_int32]*3;run.restype=ctypes.c_void_p;release.argtypes=[ctypes.c_void_p];release.restype=None
def call(p,m,w):
 ptr=run(p,m,w);demand(ptr,'null report')
 try:return json.loads(ctypes.string_at(ptr))
 finally:release(ptr)
def verify(p,m,w,r):
 count=(p+1)*6;ops=(p+1)*12*w;want=[id for j,id in enumerate(ids) if m&(1<<j)]
 demand(r.get('status')=='ok' and r['schema_version']==2 and r['case_mask']==m and r['operation_multiplier']==w and r['profile']==['quick','full'][p] and r['clock']=='thread_cpu_ns' and r['adaptive_candidate']=='monotone-ring-reentry-v2','header')
 demand([c['id'] for c in r['results']]==want,('ordered mask selection',m,[c['id'] for c in r['results']],want))
 for c in r['results']:
  id=c['id'];wide=id.startswith('topk_wide'); width=48 if wide else 24; n,k=(256,32) if id=='topk_small_random' else (8192,64)
  demand(c['input_size']==n and c['room']==k and c['key_size_bytes']==width and c['operations']==ops,'work sizes')
  demand(c['oracle_ok'] is True and c['output_digest_hex']==inv(n,k,wide),'independent full-sort digest failure: '+id)
  samples=c['samples'];demand(len(samples)==count and collections.Counter(s['order'] for s in samples)=={v:p+1 for v in ['ABC','ACB','BAC','BCA','CAB','CBA']},'unbalanced timings')
  demand(all(type(s[a]) is int and s[a]>0 for s in samples for a in ('a_ns','b_ns','c_ns')),'bad sample')
  caps=[c[t+'_scratch_capacity_bytes'] for t in 'abc'];demand(caps[0]>=n*width and all(type(cap)is int and cap%width==0 for cap in caps) and all(k*width<=cap<=max(2*k,32)*width*2 for cap in caps[1:]),'scratch wrong')
 total=len(want)*count
 return len(want),total
def main():
 invalid=[(-1,511,1),(2,511,1),(2**31-1,0,0),(-2**31,511,1),(0,0,1),(0,-1,1),(0,512,1),(0,2**31-1,4),(0,-2**31,2),(1,1,0),(1,511,-1),(1,511,5),(1,511,2**31-1),(1,511,-2**31)]
 for v in invalid:
  r=call(*v);demand(r.get('status')=='error' and r.get('schema_version')==2 and 'error' in r and not any(t in r for t in ['results','samples','a_ns','b_ns','c_ns']),'unexpected error envelope')
 groups=[(0,511,1),(1,511,1)]+[(0,1<<i,1) for i in range(9)]+[(1,0b101010101,2),(0,0b010101010,3),(1,1<<6,4),(0,0b100000001,4)]
 times=0;cases=0
 for p,m,w in groups:
  r=call(p,m,w);c,t=verify(p,m,w,r);times+=3*t;cases+=c
  if m==511 and w==1: Path(sys.argv[2],['quick','full'][p]+'.json').write_text(json.dumps(r,indent=2)+'\n')
 print(f'PASS native configured ABI: {len(groups)} configs, {cases} case profiles, {times} raw samples, {len(invalid)} malformed/range failures without partial timings')
if __name__=='__main__':main()
