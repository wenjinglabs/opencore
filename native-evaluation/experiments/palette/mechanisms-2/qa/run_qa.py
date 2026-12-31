#!/usr/bin/env python3
"""Network-free A/B conformance and requested-heap accounting; accepts already prepared sources."""
import argparse, hashlib, os, re, shutil, subprocess, sys
from pathlib import Path
here=Path(__file__).resolve().parent
ap=argparse.ArgumentParser(description=__doc__)
for key in ('baseline','candidate','tests','out'):
    ap.add_argument('--'+key,required=True,type=lambda p: Path(p).resolve())
ap.add_argument('--candidate-sha256',required=True,help='expected hash of the candidate paletted.rs')
ap.add_argument('--rustc',default=os.environ.get('RUSTC','rustc'))
a=ap.parse_args()
pinned='23c7eebd1796b7255ba56d895341b9de62314f4fe6bb9838e42091a24597fbfc'
storage='09f4ea9622d422285f430dc45ab81213cf2f8c3655df7d7f5d324095c0353b28'
digest=lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
def run(cmd,log=None):
    if log:
        with log.open('w') as f:subprocess.run(cmd,check=True,stdout=f)
    else:subprocess.run(cmd,check=True)
def compile_rs(*args):run([a.rustc,'--edition=2024','-O',*args])
def check_hash(p,ref):
    if digest(p)!=ref: raise SystemExit(f'SHA256 mismatch: {p}')
for src,expected in [(a.baseline,pinned),(a.candidate,a.candidate_sha256)]:
    check_hash(src/'paletted.rs',expected);check_hash(src/'storage.rs',storage)
if a.out.exists():sys.exit('Use a new output directory (no overwrites)')
a.out.mkdir(parents=True)
run([a.rustc,'-Vv'],a.out/'compiler.log')
for name,src in [('base',a.baseline),('trial',a.candidate)]:
    d=a.out/name;d.mkdir()
    for filename in ['paletted.rs','storage.rs']:shutil.copyfile(src/filename,d/filename)
    shutil.copyfile(a.tests/'qa-lib.rs',d/'lib.rs');shutil.copyfile(a.tests/'oracle.rs',d/'oracle.rs')
    with (d/'paletted.rs').open('ab') as f:f.write(b'\n'+(a.tests/'qa-private.rs').read_bytes())
    lib=d/f'lib{name}.rlib'
    compile_rs('--crate-type=rlib','--crate-name',name,d/'lib.rs','-o',lib)
    compile_rs('--test',d/'lib.rs','-o',d/'tests')
    run([d/'tests','--test-threads=1'],d/'unit.log')
    run([d/'tests','--ignored','--exact','paletted::tests::index_check_matches_an_entry_by_entry_scan','--test-threads=1'],d/'daily.log')
    compile_rs('--target=aarch64-linux-android','--crate-type=lib','--emit=obj',d/'lib.rs','-o',d/'android.o')
    run(['readelf','-h',d/'android.o'],d/'arm.log')
    if not re.search(r'Machine:\s+AArch64',(d/'arm.log').read_text()):raise SystemExit('not AArch64')
    if name=='trial':
        for source in [a.tests/'extended-diff.rs',here/'mechanism-diff.rs',here/'scratch-stress.rs']:
            exe=d/source.stem
            compile_rs('--extern',f"base={a.out/'base/libbase.rlib'}",'--extern',f'trial={lib}',source,'-o',exe)
            run([exe],d/(source.stem+'.log'))
    for source,workloads,prefix,head in [
        ('workers.rs','control low high broad boundary page high512 hash unique shift',['4'],''),
        ('scratch-peak.rs','high32 broad32 collision64 broad512 broad513 dense1024 unique4096 wide4096 lateoutlier',[],'case,construct_peak_increment,construct_live_increment,pack_peak_over_resident,after_drop\n'),
    ]:
        exe=d/Path(source).stem
        compile_rs('--extern',f'qa={lib}',here/source,'-o',exe)
        with (d/(exe.name+'.log')).open('w') as f:
            f.write(head);f.flush()
            for case in workloads.split():subprocess.run([exe,*prefix,case],stdout=f,check=True)
print('Checks completed:',a.out)
