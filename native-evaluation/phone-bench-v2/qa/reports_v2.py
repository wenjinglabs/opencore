#!/usr/bin/env python3
"""Validate host quick/full A/B/C against independent tuple sort (not phone performance)."""
import argparse,collections,json,subprocess
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('exe',type=Path); p.add_argument('out',type=Path);args=p.parse_args()
def demand(ok,msg):
 if not ok: raise ValueError(msg)
def digest(items):
 m=(1<<64)-1; h=0x8ca3f84de127b965
 for v in items:h=((((h<<11)|(h>>53))&m)*0x9e3779b185ebca87&m)^(v&m)
 return f'{h:016x}'
EXPECT={'topk_shuffled','topk_descending','topk_ascending','topk_late_break','topk_runs','topk_early_break','topk_small_random','topk_wide_shuffled','topk_wide_descending'}
def inv(n,k,wide):
 cells=[((i%128-64)**2+(i//128-64)**2,i%128-64,i//128-64,1<<(i%24)) for i in range(n)]
 if wide:
  cells=[row[:3]+tuple((1<<(i%64)) if w==(i//64)%4 else 0 for w in range(4)) for i,row in enumerate(cells)]
 return digest(v for t in sorted(cells)[:k] for v in t)
def execute(argv):
 z=subprocess.run([str(args.exe.resolve()),*argv],capture_output=True,timeout=150)
 return z.returncode,json.loads(z.stdout)
args.out.mkdir(exist_ok=True,parents=True)
for bad in [[],['2'],['-1'],['oops'],['2147483648']]:
 rc,r=execute(bad)
 demand(rc and r['schema_version']==2 and r['status']=='error' and not any(x in r for x in ['results','samples']),'bad input incorrectly yielded results')
print('PASS five invalid invocations')
for profile,nreps,orders in [('quick',1,6),('full',2,12)]:
 rc,r=execute([str(nreps-1)])
 demand(r['upstream']=='97dd36553a67cbd7af3038603464f7725b9efaa0' and r['old_candidate']=='740940f2d591f8ebcc797710720d3df1b396a8a3' and isinstance(r['adaptive_candidate'],str) and len(r['adaptive_candidate'])>0,'variant identity')
 demand(not rc and r['schema_version']==2 and r['status']=='ok' and r['profile']==profile and r['clock']=='thread_cpu_ns','envelope')
 results=r['results']
 demand({c['id'] for c in results}==EXPECT and len(results)==9,'case coverage')
 for c in results:
  samples=c['samples'];id=c['id'];n=c['input_size'];k=c['room']
  wide=id.startswith('topk_wide'); width=48 if wide else 24
  demand(c['key_size_bytes']==width and (n,k)==((256,32) if id=='topk_small_random' else (8192,64)) and c['operations']==12*nreps,'workload changed')
  demand(type(n) is int and type(k) is int and 0<k<n and c['operations']>0,(id,'workload'))
  demand(c['oracle_ok'] is True and c['output_digest_hex']==inv(n,k,wide),(id,'independent lattice digest',c['output_digest_hex'],inv(n,k,wide)))
  demand(len(samples)==orders and collections.Counter(s['order'] for s in samples)=={s:nreps for s in ['ABC','ACB','BAC','BCA','CAB','CBA']},(id,'unbalanced orders'))
  demand(all(type(s[a]) is int and s[a]>0 for s in samples for a in ['a_ns','b_ns','c_ns']),(id,'absent/nonpositive timer'))
  caps=[c[x+'_scratch_capacity_bytes'] for x in 'abc']
  demand(all(type(x) is int and x>0 and x%width==0 for x in caps) and caps[0]>=n*width,(id,'scratch not in bytes',caps))
  assert caps[1]<=max(32,2*k)*width*2 and caps[2]<=max(32,3*k)*width*2,(id,'runaway scratch',caps)
  print(profile,id,n,k,c['operations'],c['output_digest_hex'],caps,len(samples))
 (args.out/(profile+'.json')).write_text(json.dumps(r,indent=2)+'\n')
print('PASS 18 profiled cases, independent digests, raw times, all permutations')
