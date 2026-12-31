#!/usr/bin/env python3
"""Exact selected .25 F256 data-operation materialization profile, no production."""
import sys,hashlib,subprocess,shutil
from pathlib import Path
h=Path(__file__).resolve().parent;ne=h.parent;root=ne.parent
out=Path(sys.argv[1]).resolve()
if out.exists():raise SystemExit("fresh generated tree required")
def ck(p,d):
 if hashlib.sha256(p.read_bytes()).hexdigest()!=d:raise SystemExit("source pin mismatch "+str(p))
# Actual selected separate .25 archive uses exact these331 source leaves.
m=ne/'voxel-opt/release-025-native-preparation/results/separate-source-331.sha256'
ck(m,'5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d')
rows=m.read_text().splitlines();assert len(rows)==331
for line in rows:
 d,f=line.split(maxsplit=1);ck(root/f,d)
d=ne/'multi-y-finite-durable';subprocess.run([sys.executable,str(d/'prepare.py'),str(out)],check=True)
for line in (d/'results/generated.sha256').read_text().splitlines():
 x,f=line.split(maxsplit=1);ck(out/f,x)
# Actual selected F256 facade used by the JNI route, not synthetic alternate
# owner. The standalone durable core has exactly this same underlying code.
shutil.copyfile(ne/'multi-y-finite-jni/native/facade.rs',out/'facade.rs')
# Known exact requested allocation test profiler from completed earlier study
# (only global allocator diagnostics in this probe, no state/source change).
counter=ne/'resident-state-layout/counter.rs'
old=ne/'resident-state-layout/results/SHA256SUMS';ck(old,'b8b300263b82ffa0a341849620968a0a0edfc5f17b5425cce49d0b2b8a295aa2')
expected=next(line.split(maxsplit=1)[0]for line in old.read_text().splitlines()if line.endswith('  ./counter.rs'));ck(counter,expected)
shutil.copyfile(counter,out/'counter.rs')
shutil.copyfile(h/'profile.rs',out/'material_probe.rs')
p=out/'generator.rs';ck(p,'6d3baedf42c57670e05329ed53ca355aad9e66a1a9148567edb73b913b5eb2a3')
# Test-only per-call measurement entry. Actual materialized function body
# unchanged in baseline; normal builds do NOT include instrumentation.
s=p.read_text();anchor='pub fn materialized(d:&delta::Delta,k:Key,ids:&[u16;8],out:&mut[u16;HOT_CELLS])->Result<(),delta::Error>{'
assert s.count(anchor)==1;s=s.replace(anchor,anchor+'\n #[cfg(material_profile)]let _trace=crate::material_probe::enter(d,k);')
p.write_text(s)
s=(out/'finite_main.rs').read_text()+'\nmod facade;mod counter;mod material_probe;fn main(){material_probe::run();}\n'
(out/'material_main.rs').write_text(s)
