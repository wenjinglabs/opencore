#!/usr/bin/env python3
"""Malformed report tests use only generated local host data."""
from pathlib import Path
import subprocess,sys,tempfile,json,copy,os
base=Path(sys.argv[1]);ref=base/'reference.json';q=json.loads((base/'host-quick.json').read_text());alloc=json.loads((base/'host-alloc-full.json').read_text())
def runs(p,android=False,reference=ref):return subprocess.run([sys.executable,str(Path(__file__).with_name('verify_report.py')),str(p),str(reference),*(['--android']if android else [])],capture_output=True,text=True,timeout=5)
def no(mutate,source=q,android=False):
 r=copy.deepcopy(source);mutate(r);f=out/'bad.json';f.write_text(json.dumps(r));v=runs(f,android);assert v.returncode and not v.stdout,(r,v.stdout,v.stderr)
with tempfile.TemporaryDirectory() as d:
 out=Path(d)
 for name in ['host-quick.json','host-full.json','host-alloc-full.json']:assert runs(base/name).returncode==0
 # Host cannot be presented as Android physical result.
 assert runs(base/'host-quick.json',True).returncode!=0
 for mutate in [
  lambda r:r.pop('report_valid'),lambda r:r.update(report_valid=False),lambda r:r.update(report_schema_version=True),lambda r:r.update(source_identity='0'*64),lambda r:r.update(unknown=1),lambda r:r.update(network=True),lambda r:r.update(rendered_frames=False),lambda r:r.update(clock='wrong'),lambda r:r.update(elapsed_wall_ms=1),lambda r:r['workloads'][0]['owner_memory'].update(metadata_bytes=0),
  lambda r:r['workloads'].pop(),lambda r:r['workloads'][0]['pairs'].pop(),lambda r:r['workloads'][0]['pairs'][0].update(order='FA'),lambda r:r['workloads'][0]['pairs'][0].update(a_cpu_ns=0),lambda r:r['workloads'][0]['pairs'][0].update(f_cpu_ns=2**65),lambda r:r['workloads'][0]['pairs'][0].update(sections=0),
  lambda r:r['workloads'][0]['center'].__setitem__(0,False),lambda r:r['workloads'][0].update(seed=41.0),lambda r:r['workloads'][0].update(operations_per_sample=2.0),lambda r:r['workloads'][0]['pairs'][0].update(sections=36.0),lambda r:r['workloads'][0]['owner_memory'].update(current_jobs=False),lambda r:r['workloads'][0]['named_requested_backing'].update(scope_wire_count=18.0),
  lambda r:r['workloads'][0].update(oracle_wire_sha256='0'*64),lambda r:r['workloads'][0].update(oracle_state_sha256='0'*64),lambda r:r['workloads'][0].update(oracle_ok=False),lambda r:r['workloads'][0]['owner_memory'].update(peak_bytes=0),
 ]:no(mutate)
 no(lambda r:r['workloads'][0]['allocation']['f'].update(allocs=0),alloc)
 no(lambda r:r['workloads'][0]['allocation']['a'].update(cumulative_requested_bytes=0),alloc)
 dup=out/'bad.json';dup.write_text((base/'host-quick.json').read_text().replace('{"report_schema_version":1,','{"report_schema_version":1,"report_schema_version":1,',1));assert runs(dup).returncode and not runs(dup).stdout
 dup.write_text('x'*70000);assert runs(dup).returncode and not runs(dup).stdout
 wrapped={"local_only":True,"thermal_status_start":0,"thermal_status_end":1,"thermal_observation":"changed_or_severe","physical_temperature_celsius":None,"native_report":q}
 good=out/'good.json';good.write_text(json.dumps(wrapped));v=runs(good);assert v.returncode==0 and 'changed_or_severe'in v.stdout
 no(lambda r:r.update(thermal_status_start=3),wrapped);no(lambda r:r.update(thermal_observation='same_reported_status'),wrapped)
 badref=out/'reference.json';x=json.loads(ref.read_text());x['full'][0]['seed']=42;badref.write_text(json.dumps(x));v=runs(base/'host-quick.json',reference=badref);assert v.returncode and not v.stdout
 fifo=out/'fifo';os.mkfifo(fifo);v=runs(fifo);assert v.returncode and not v.stdout
 link=out/'link';link.symlink_to((base/'host-quick.json').resolve());v=runs(link);assert v.returncode and not v.stdout
 print("PASS local full/quick/alloc generated reports, thermal envelope,36 malformed/target/path/reference refuses: no partial output")
