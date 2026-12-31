#!/usr/bin/env python3
"""Use fixed pin and one patch. Measures CPU windows, NOT frame time."""
import argparse,csv,hashlib,json,os,statistics,subprocess,tempfile
from pathlib import Path
h=lambda x:hashlib.sha256(x.read_bytes()).hexdigest()
P=argparse.ArgumentParser()
for x in ['source','patch','patched_sha','out','rustc','cpu']:P.add_argument(x)
a=P.parse_args();out=Path(a.out);out.mkdir(exist_ok=True,parents=True);os.sched_setaffinity(0,{int(a.cpu)})
here=Path(__file__).resolve().parent
assert h(Path(a.source))=='347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47'
with tempfile.TemporaryDirectory() as w:
 w=Path(w);patched=w/'candidate.rs';subprocess.run(['patch','--batch','-s','-o',patched,a.source,a.patch],check=True);assert h(patched)==a.patched_sha
 codes={}
 for v,p in [('base',Path(a.source)),('candidate',patched)]:
  s=p.read_text();x=w/(v+'-test.rs');x.write_text('use std::collections::BTreeMap;\n'+s[s.index('/// Free vertex ranges:'):s.index('/// One vertex buffer of the arena')]+(here/'window.rs').read_text())
  subprocess.run([a.rustc,'--edition=2024','-Copt-level=3','-Awarnings',x,'-o',w/v],check=True)
 dig=None; rows=[]; Q=['p50','p95','p99','max']
 for i in range(15):
  for v in (['base','candidate'] if i%2==0 else ['candidate','base']):
   data=subprocess.check_output([w/v],text=True).strip().split(',');r=dict(zip(Q,map(int,data[:4])));r.update(pair=i,version=v,digest=data[-1]);dig=dig or data[-1];assert dig==data[-1];rows.append(r);codes[i,v]=r
 with (out/'cpu-windows.csv').open('w') as f:c=csv.DictWriter(f,fieldnames=['pair','version',*Q,'digest'],lineterminator='\n');c.writeheader();c.writerows(rows)
 summary={q:dict(base_med_ns=statistics.median(codes[i,'base'][q] for i in range(15)),new_med_ns=statistics.median(codes[i,'candidate'][q] for i in range(15)),paired_med_pct=round(statistics.median(100*(codes[i,'candidate'][q]/codes[i,'base'][q]-1) for i in range(15)),3)) for q in Q};(out/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');print(summary)
