#!/usr/bin/env python3
"""Offline harness using the actual pinned source; no wgpu or assets required."""
import argparse,csv,hashlib,json,os,platform,shutil,statistics,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
BASE='347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47'
NEXT='559e51e8ffbe442a4a645126eeac3094e99c78fb843afcd2936e165a0fd36b98'
def digest(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def run(xs): return subprocess.check_output(list(map(str,xs)),text=True)
def main():
 ap=argparse.ArgumentParser();ap.add_argument('source',type=Path);ap.add_argument('--rustc',default='rustc');ap.add_argument('--out',type=Path,required=True);ap.add_argument('--pairs',type=int,default=15);ap.add_argument('--cpu',type=int);ap.add_argument('--android',action='store_true')
 a=ap.parse_args();assert digest(a.source)==BASE; a.out.mkdir(parents=True,exist_ok=True)
 if a.cpu is not None: os.sched_setaffinity(0,{a.cpu})
 work=Path(tempfile.mkdtemp()); vfiles={}; results={}; counts={}
 try:
  subprocess.run(['patch','--batch','-s','-o',str(work/'next.rs'),str(a.source.resolve()),str(HERE/'freelist.patch')],check=True)
  assert digest(work/'next.rs')==NEXT
  for variant,p in [('base',a.source),('new',work/'next.rs')]:
   s=p.read_text();part=s[s.index('/// Free vertex ranges:'):s.index('/// One vertex buffer of the arena')]
   tests=s[s.index('    #[test]\n    fn free_ranges_coalesce()'):s.index('    fn read(device:')]
   code='use std::collections::BTreeMap;\nconst GRAIN:u64=256;\n'+part+'\n'+tests+'\n'+(HERE/'probe.rs').read_text()
   path=work/f'{variant}.rs';path.write_text(code)
   exe=work/variant
   flags=[a.rustc,'--edition=2024','-Awarnings','-C','opt-level=3',str(path)]
   subprocess.run(flags+['-o',str(exe)],check=True);subprocess.run(flags+['--test','-o',str(exe)+'.test'],check=True)
   (a.out/f'{variant}-tests.txt').write_text(run([str(exe)+'.test']))
   if a.android: subprocess.run(flags+['--target','aarch64-linux-android','--emit=obj','-o',str(exe)+'.o'],check=True);print(variant,run(['file',str(exe)+'.o']).strip())
   vfiles[variant]=exe; results[variant]=run([exe,'qa']).strip()
   # Separate instrumentation binary. Keep timing executable untouched.
   assert code.count('find(|(_, l)| **l >= len)')==1
   path.write_text(code.replace('find(|(_, l)| **l >= len)','find(|(_, l)| { VISITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed); **l >= len })'))
   subprocess.run(flags+['-o',str(exe)+'.count'],check=True)
   counts[variant]=run([str(exe)+'.count','metrics']).strip().splitlines()
  assert results['base']==results['new'];print('QA:',results);(a.out/'qa.txt').write_text(str(results)+'\n')
  (a.out/'visits.json').write_text(json.dumps(counts,indent=2)+'\n')
  print('Counters/size:',counts)
  pairs=[];checks={};cpu={}
  for i in range(a.pairs):
   for v in (('base','new') if i%2==0 else ('new','base')):
    rows=run([vfiles[v],'bench']).strip().splitlines()
    for r in rows:
     name,ns,dig=r.split(',');ns=int(ns)
     assert checks.setdefault(name,dig)==dig
     cpu.setdefault((i,v),{})[name]=ns
     pairs.append((i,v,name,ns,dig))
  with (a.out/'paired.csv').open('w') as f:
   w=csv.writer(f,lineterminator='\n');w.writerow(['pair','version','scenario','thread_cpu_ns','digest']);w.writerows(pairs)
  print('median of paired percentage differences; negative = less thread CPU')
  summary={}
  for name in checks:
   vs=[100*(cpu[(i,'new')][name]/cpu[(i,'base')][name]-1) for i in range(a.pairs)]
   summary[name]={'median_paired_pct':round(statistics.median(vs),3),'new_faster_pairs':sum(v<0 for v in vs),'pairs':len(vs),'base_median_ns':int(statistics.median(cpu[i,'base'][name] for i in range(a.pairs))),'new_median_ns':int(statistics.median(cpu[i,'new'][name] for i in range(a.pairs)))}
  print(summary);(a.out/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
  (a.out/'environment.txt').write_text(platform.platform()+'\n'+run([a.rustc,'-Vv'])+f'affinity={sorted(os.sched_getaffinity(0))}\nrelease opt-level=3, edition=2024; deterministic synthetic allocator traces, CLOCK_THREAD_CPUTIME_ID\n')
 finally:shutil.rmtree(work)
if __name__=='__main__':main()
