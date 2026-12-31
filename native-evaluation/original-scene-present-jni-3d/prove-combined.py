#!/usr/bin/env python3
"""Verify the previous exact Core source closure and create two candidate trees.

A includes the whole generator-only source parent directories plus host gates.
B contains only prior approved source + exact new dependency whitelist.
No production files, commits, builds, APK, keystore or user saves are modified.
"""
from pathlib import Path,PurePosixPath
import argparse,hashlib,subprocess,zipfile,shutil
h=Path(__file__).resolve().parent;repo=h.parent.parent;base='native-evaluation/'
p=argparse.ArgumentParser();p.add_argument('previous_core',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
assert a.previous_core.stat().st_size<=32*1024*1024
assert hashlib.sha256(a.previous_core.read_bytes()).hexdigest()=='1623c513da85d51e8b0465f7789a701df777a61df8a8fe710660c3f5049e754e','exact previous 0.20 Core hash required'
a.out.mkdir(parents=True,exist_ok=False)
old={}
with zipfile.ZipFile(a.previous_core) as z:
 for p in z.namelist():
  if not p.startswith('source/'+base):continue
  f=PurePosixPath(p.removeprefix('source/'));assert f.is_relative_to(base) and '..' not in f.parts
  name=str(f);assert name not in old
  data=z.read(p);assert data==(repo/name).read_bytes(),name
  old[name]=data
assert len(old)==198
extra=(h/'release-closure-extra.txt').read_text().splitlines();assert len(extra)==49 and not set(extra)&set(old)
common=dict(old)
for name in extra:
 assert name.startswith(base) and '..' not in PurePosixPath(name).parts
 data=(repo/name).read_bytes();assert b'\0' not in data and len(data)<=1024*1024
 data.decode('utf-8');common[name]=data
assert len(common)==247
for name in ('A','B'):
 d=a.out/name;d.mkdir()
 for f,data in common.items():
  target=d/f;target.parent.mkdir(parents=True,exist_ok=True);target.write_bytes(data)
A=a.out/'A';B=a.out/'B'
# Exact top-level authored generator scripts and fixture sources (never results,
# external archives, filesDir or arbitrary recursive trees).
for src in {Path(f).parent for f in extra}:
 for f in (repo/src).glob('*.rs'):
  target=A/src/f.name
  if not target.exists():target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(f,target)
# Host-only test dependencies, omitted from the Core release source whitelist.
for rel in ('voxel-opt/typed-inspector-qa','streaming-android-preview/tests','streaming-editable-android/tests','original-scene-jni-3d/tests','original-scene-present-jni-3d/tests'):
 for f in (h.parent/rel).rglob('*'):
  if f.is_file() and f.suffix in ('.java','.c','.h','.rs','.py','.sh'):
   target=A/f.relative_to(repo);target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(f,target)
audit='native-evaluation/voxel-opt/release-audit/bundle.py'
(A/audit).parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(repo/audit,A/audit)
for d in (A,B):
 command=['git','apply','--whitespace=nowarn']
 if d==B:command+=['--exclude=native-evaluation/voxel-opt/typed-inspector-qa/run-host.sh','--exclude=native-evaluation/voxel-opt/release-audit/bundle.py']
 subprocess.run(command+[str(h/'production.patch')],cwd=d,check=True)
# Byte equality for every shared source, including updated exact build files.
for f in common:assert (A/f).read_bytes()==(B/f).read_bytes(),f
files_b={str(p.relative_to(B))for p in B.rglob('*')if p.is_file()}
assert files_b==set(common)
print(f'PASS prior198 source byte identity + new49 exact closure, A full authored build + host tests; B={len(files_b)} files, common byte-identical after narrow patch')
