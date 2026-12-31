#!/usr/bin/env python3
"""Count first-fit visits per 32 ops; deterministic, not timing."""
import argparse,json,subprocess,tempfile,hashlib
from pathlib import Path
P=argparse.ArgumentParser()
for x in ['source','patch','patched_sha','out','rustc']:P.add_argument(x)
a=P.parse_args();out=Path(a.out);out.mkdir(exist_ok=True,parents=True);here=Path(__file__).resolve().parent;h=lambda x:hashlib.sha256(x.read_bytes()).hexdigest()
assert h(Path(a.source))=='347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47'
with tempfile.TemporaryDirectory() as td:
 w=Path(td);p=w/'candidate.rs';subprocess.run(['patch','--batch','-s','-o',p,a.source,a.patch],check=True);assert h(p)==a.patched_sha
 results={};dig=None
 for v,f in [('base',Path(a.source)),('candidate',p)]:
  s=f.read_text();t=s[s.index('/// Free vertex ranges:'):s.index('/// One vertex buffer of the arena')]
  t=t.replace('find(|(_, l)| **l >= len)','find(|(_, l)| { VISITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed); **l >= len })')
  u=(here/'window.rs').read_text().replace('let b = now();','let b = VISITS.load(Ordering::Relaxed);').replace('let elapsed = now() - b;', 'let elapsed = VISITS.load(Ordering::Relaxed) - b;')
  assert u.count('VISITS.load')==2
  x=w/'src.rs';x.write_text('use std::collections::BTreeMap;\nuse std::sync::atomic::AtomicU64;\nstatic VISITS:AtomicU64=AtomicU64::new(0);\n'+t+u)
  subprocess.run([a.rustc,'--edition=2024','-Copt-level=3','-Awarnings',x,'-o',w/v],check=True)
  row=subprocess.check_output([w/v],text=True).strip().split(',');dig=dig or row[-1];assert dig==row[-1];results[v]=dict(zip(['p50','p95','p99','max'],map(int,row[:4])))
 print(results);(out/'visits-per-window.json').write_text(json.dumps(results,indent=2)+'\n')
