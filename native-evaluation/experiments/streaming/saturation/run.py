#!/usr/bin/env python3
"""Exact-source selection and readiness sections, logical world fixtures. No assets/GPU/network."""
import argparse,csv,hashlib,json,os,statistics,subprocess,tempfile
from pathlib import Path
here=Path(__file__).resolve().parent
ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('inputs',type=Path);ap.add_argument('--output',type=Path,required=True);ap.add_argument('--rustc',default='rustc');ap.add_argument('--pairs',type=int,default=9);ap.add_argument('--cpu',type=int);ap.add_argument('--android-object',action='store_true');a=ap.parse_args()
assert a.pairs>0
def check(p,h):
 b=p.read_bytes()
 if hashlib.sha256(b).hexdigest()!=h:raise RuntimeError('unexpected: '+str(p))
 return b.decode()
sources={'streaming.rs':'313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48','bounded.rs':'779673438578d5f4e21a0e69fa67054dee8af33cf9b2af22986d9cb487663d71','dynamic_emission.rs':'cb685071eeb9141d46b32b0e23aaf859ca622f473de28271c467b50a5547d8fd','LICENSE':'b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df','THIRD_PARTY_NOTICES.md':'7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a'}
files={k:check(a.inputs/k,v) for k,v in sources.items()}
patch=check(here/'saturation.patch','c62016783a0674a1979072d8c4b3d895b4fa0398b99f9f94f296649b464d75b6')
def segment(s,start,end):
 p=s.index(start);line=s.rfind('\n',0,p)+1
 # Include the hoisted room declaration for the candidate only.
 prev=s.rfind('\n',0,line-1)+1
 if s[prev:line].lstrip().startswith('let room ='):line=prev
 return s[line:s.index(end,p)]
def compile_source(s):
 light=segment(s,'for &(x, z) in world.dirty_light.iter() {','        for (_, x, z) in light.drain(..)')
 mesh=segment(s,'columns.extend(world.dirty_sections.columns());','        for (_, x, z, sections) in candidates.drain(..)')
 sel=files['bounded.rs'].split('#[cfg(test)]')[0]
 ready=files['dynamic_emission.rs'].split('pub(super) fn light_region_ready',1)[1].split('#[cfg(test)]')[0]
 shim=(here/'shim.rs').read_text().replace('// INSERT_LIGHT',light).replace('// INSERT_MESH',mesh)
 return shim+'\nmod bounded {\n'+sel+'}\nuse bounded::nearest_first;\nmod dynamic {use super::*;\npub(super) fn light_region_ready'+ready+'}\nuse dynamic::light_region_ready;\n'+(here/'probe.rs').read_text()
def run(cmd):return subprocess.check_output(list(map(str,cmd)),text=True).strip()
if a.cpu is not None:os.sched_setaffinity(0,{a.cpu})
a.output.mkdir(exist_ok=True,parents=True)
with tempfile.TemporaryDirectory() as d:
 d=Path(d);p=d/'candidate.rs';p.write_text(files['streaming.rs']);subprocess.run(['patch','--batch','--fuzz=0',str(p)],input=patch.encode(),check=True)
 c=check(p,'29a14ac3f007d47158489a1f5a7afd9fcf5d6130df7804cb58eba1038d8fee31')
 qa={};counts={};rows=[];digests={};stats={}
 for label,source in [('base',files['streaming.rs']),('candidate',c)]:
  p=d/(label+'.rs');p.write_text(compile_source(source));exe=d/label;cmd=[a.rustc,'--edition=2024','-C','opt-level=3','-A','warnings',str(p)]
  subprocess.run(cmd+['-o',str(exe)],check=True);qa[label]=run([exe,'qa'])
  if a.android_object:
   obj=d/(label+'.o');subprocess.run(cmd+['--target','aarch64-linux-android','--emit=obj','-o',str(obj)],check=True);b=obj.read_bytes();assert b[:6]==b'\x7fELF\x02\x01' and int.from_bytes(b[16:18],'little')==1 and int.from_bytes(b[18:20],'little')==183
  cnt=d/(label+'-count');subprocess.run(cmd+['--cfg','probe_counts','-o',str(cnt)],check=True)
  counts[label]={}
  for line in run([cnt]).splitlines():
   k,h,ns,lr,dist,lit,li,peak,p99=line.split(',');assert digests.setdefault(k,h)==h;counts[label][k]={'light_ready_calls':int(lr),'distance_calls':int(dist),'lit_membership_checks':int(lit),'lighting_membership_checks':int(li),'peak_two_candidate_vec_capacity_bytes':int(peak)}
 assert qa['base']==qa['candidate']
 for i in range(a.pairs):
  for label in (['base','candidate'] if i%2==0 else ['candidate','base']):
   for line in run([d/label]).splitlines():
    k,h,ns,*_,p99=line.split(',');assert digests[k]==h;rows.append([i,label,k,int(ns),int(p99),h]);stats[i,label,k]=int(ns)
 summary={}
 for k in digests:
  pairs=[100*(stats[i,'candidate',k]/stats[i,'base',k]-1) for i in range(a.pairs)]
  summary[k]={'median_paired_thread_cpu_pct':round(statistics.median(pairs),3),'candidate_faster_pairs':sum(x<0 for x in pairs),'pairs':len(pairs)}
 with open(a.output/'paired.csv','w') as f:
  w=csv.writer(f,lineterminator='\n');w.writerow(['pair','version','case','timed_stage_cpu_ns','p99_stage_cpu_ns','digest']);w.writerows(rows)
 for name,data in [('differential',qa),('counts',counts),('summary',summary)]: (a.output/(name+'.json')).write_text(json.dumps(data,indent=2)+'\n')
 (a.output/'environment.txt').write_text(run([a.rustc,'-Vv'])+'\naffinity='+str(sorted(os.sched_getaffinity(0)))+'\n')
 print(qa,summary,counts['base']['full'],counts['candidate']['full'])
