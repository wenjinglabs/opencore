#!/usr/bin/env python3
"""Exact selected .25 F256 data-operation materialization profile, no production."""
import sys,hashlib,subprocess,shutil
from pathlib import Path
h=Path(__file__).resolve().parent;ne=h.parent;root=ne.parent
out=Path(sys.argv[1]).resolve();mode=sys.argv[2]if len(sys.argv)>2 else'core';arm=sys.argv[3]if len(sys.argv)>3 else'A'
assert mode in ('core','finite')and arm in('A','B')
if out.exists():raise SystemExit("fresh generated tree required")
def ck(p,d):
 if hashlib.sha256(p.read_bytes()).hexdigest()!=d:raise SystemExit("source pin mismatch "+str(p))
# Actual selected separate .25 archive uses exact these331 source leaves.
m=ne/'voxel-opt/release-025-native-preparation/results/separate-source-331.sha256'
ck(m,'5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d')
rows=m.read_text().splitlines();assert len(rows)==331
for line in rows:
 d,f=line.split(maxsplit=1);ck(root/f,d)
d=ne/'multi-y-finite-durable'
src=d if mode=='core' else ne/'multi-y-finite-jni'
subprocess.run([sys.executable,str(src/'prepare.py'),str(out)],check=True)
if mode=='core':
 for line in (d/'results/generated.sha256').read_text().splitlines():
  x,f=line.split(maxsplit=1);ck(out/f,x)
if mode=="core":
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
if arm=='B':
 s=p.read_text();a=s.index('pub fn base(');b=s.index('pub const MAX_SAVE_WIRE:',a)
 s=s[:a]+(h/'direct-materialized.rs').read_text()+'\n'+s[b:]
 p.write_text(s)
if mode=='core':
 shutil.copyfile(h/'verify_direct.rs',out/'verify_direct.rs')
 # Baseline and candidate instrument only actual core profile builds.
 s=p.read_text();anchor='pub fn materialized(d:&delta::Delta,k:Key,ids:&[u16;8],out:&mut[u16;HOT_CELLS])->Result<(),delta::Error>{'
 assert s.count(anchor)==1;s=s.replace(anchor,anchor+'\n #[cfg(material_profile)]let _trace=crate::material_probe::enter(d,k);')
 p.write_text(s)
 s=(out/'finite_main.rs').read_text()+'''
extern crate self as streaming_world_delta_store;
mod store;mod durable;mod filesdir;mod facade;mod counter;mod material_probe;
#[cfg(test)]mod store_tests;#[cfg(test)]mod verify;#[cfg(test)]mod verify_direct;
fn main(){material_probe::run();}
'''
 (out/'material_main.rs').write_text(s)
