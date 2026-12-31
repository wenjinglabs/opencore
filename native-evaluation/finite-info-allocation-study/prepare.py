#!/usr/bin/env python3
"""Reconstruct exact .26 selected Java sources and generated-only transfer variant."""
from pathlib import Path
import hashlib,subprocess,sys,zipfile,shutil,json
here=Path(__file__).resolve().parent
repo=here.parent.parent
commit='b6b356e153dfa37c1ab32e09f7b16fe8c97c0512';tree='68d0d2e08b53a325efe0daef63d7d81daa7a3f81'
prefix='native-evaluation/voxel-opt/android/src/io/opencore/voxelpreview/'
def sha(b):return hashlib.sha256(b).hexdigest()
def git(*args):return subprocess.check_output(['git','-C',str(repo),*args])
def pin(p,h):assert sha(p.read_bytes())==h,p
assert git('show','-s','--format=%T',commit).decode().strip()==tree
apk=Path(sys.argv[1]).resolve();host=Path(sys.argv[2]).resolve();out=Path(sys.argv[3]).resolve()
assert len(sys.argv)==4 and not out.exists()
pin(apk,'b4a3e3a9dddd815e919ddf2a84db089de10242f4c859fd293fd35e5957c14fa4')
with zipfile.ZipFile(apk) as z:
 assert sha(z.read('lib/arm64-v8a/libvoxelpreview.so'))=='8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643'
 assert sha(z.read('classes.dex'))=='ac1b51a08d35681095ce543bf432308712b4234cae81c3a105fd082118ce9566'
# Same native closure as exact .25 prior; actual previously generated A isolated selected finite26 host and exact JNI allocation implementation.
pin(host/'libfinite3d.so','80ee782444680c8f1098cbd480ba11e86be119931d994974fa874eb3fe14ef36')
pin(host.parent/'generated/jni.c','161625b171152c61ff722c58e97344bb131da7ea3e589b54d02440f1a01d026d')
jni=(host.parent/'generated/jni.c').read_text()
assert jni.count('jlongArray a=(*e)->NewLongArray(e,INFO);')==1 and jni.count('(*e)->SetLongArrayRegion(e,a,0,INFO,out)')==1
prev=here.parent/'finite-authority-jni-study'
pin(prev/'results/SHA256SUMS','fcc75a49bafb7ff3a426283d01e0be1b96e72ef461ee2b7eaa91b77354a41cbf')
subprocess.run(['sha256sum','--status','-c','results/SHA256SUMS'],cwd=prev,check=True)
names=['FiniteScene3DInfo','FiniteScene3DActionProof','FiniteScene3DRoute','FiniteScene3DExecution','FiniteScene3DJniCalls','EglOwnerLoop','StreamingEntryGate','FiniteScene3DCpuPort','FiniteScene3DOwnerPort','FiniteScene3DManualSession','FiniteScene3DEntryHandoff','EditableScene3DInfo']
base={}
for n in names+['FiniteScene3DPreview']:
 b=git('show',f'{commit}:{prefix}{n}.java');base[n]=b
 assert (repo/prefix/(n+'.java')).read_bytes()==b,n
 print(sha(b),n+'.java')
assert sha(base['FiniteScene3DInfo'])=='c1fc4f4d1af9e9720ce9ba210dbe0a4f9763a4008d409bb695d5c7952df7633c'
assert sha(base['FiniteScene3DPreview'])=='1a5481682c4e27a67c75094f08efd352b0560e9f2d3b36602928bc63c83e558e'
assert (host.parent/'generated/tests/FiniteScene3DPreview.java').read_text().replace('loadLibrary("finite3d")','loadLibrary("voxelpreview")')==base['FiniteScene3DPreview'].decode()
out.mkdir()
for arm in ('A','B'):
 p=out/arm;p.mkdir()
 for n in names:(p/(n+'.java')).write_bytes(base[n])
 # Only selected JNI binding library name differs from app; exact same DSO
 # both arms (normal A, NOT previous first-key experiment F).
 if arm=='B':subprocess.run([sys.executable,str(here/'patch.py'),str(p)],check=True)
 reader='package io.opencore.voxelpreview; final class InfoReader { '+('' if arm=='A' else 'private static final Object DIRECT=new Object(); ')+'static FiniteScene3DInfo read(long lease){ return '+('FiniteScene3DInfo.checked(FiniteScene3DPreview.nativeFinite3DInfo(lease),lease)' if arm=='A' else 'FiniteScene3DInfo.readNative(lease,DIRECT,false).take(lease,DIRECT,false)')+'; }}\n'
 (p/'InfoReader.java').write_text(reader)
 print(arm,'strict generated-only selected .26 Java')
 if arm=='B':
  a=(out/'A/FiniteScene3DInfo.java').read_text();b=(p/'FiniteScene3DInfo.java').read_text()
  assert a.endswith('}\n') and b.startswith(a[:-2])
  pred='return durable(a)&&cpu(a,expected)&&rendering(a)?new FiniteScene3DInfo(a):null;'
  assert a.count(pred)==1 and b.count(pred)==2
  print('PASS original checked(raw) and all strict parser source byte-for-byte unchanged; only private exact predicate + owned native transfer appended')
 for n in names:print(sha((p/(n+'.java')).read_bytes()),arm,n+'.java')
