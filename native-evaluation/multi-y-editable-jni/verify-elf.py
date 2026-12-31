#!/usr/bin/env python3
"""Check final standalone plus combined ARM ABIs/stack/deps/imports from actual DSO."""
from pathlib import Path
import os,subprocess,re,hashlib,sys
h=Path(__file__).resolve().parent
ndk=Path(os.environ['NDK_LLVM']);stand,combined,old=map(Path,sys.argv[1:])
prefix='Java_io_opencore_voxelpreview_EditableScene3DPreview_'
new={prefix+n for n in re.findall(r'\bJ\((nativeEditable3D\w+)\)',(h/'native/jni.c').read_text())}
prior=set(re.findall(r'\b(Java_\w+);',(old/'A/native-evaluation/voxel-opt/native/exports.map').read_text()))
assert len(new)==26 and len(prior)==74 and not prior&new
for path,expected in [(stand/'libeditable3d.so',new),(combined/'libvoxelpreview-arm64.so',prior|new)]:
 s=subprocess.check_output([ndk/'llvm-readelf','-h','-l','-d','--dyn-syms',path],text=True)
 actual={x.split()[-1]for x in subprocess.check_output([ndk/'llvm-nm','--dynamic','--defined-only',path],text=True).splitlines()}
 assert actual==expected
 loads=re.findall(r'^\s+LOAD\s+.*',s,re.M);stack=re.findall(r'^\s+GNU_STACK\s+.*',s,re.M)
 assert len(loads)==4 and all(v.endswith('0x4000')for v in loads)
 assert len(stack)==1 and re.search(r'\bRW\s+0x[0-9a-f]+$',stack[0])
 deps=set(re.findall(r'\(NEEDED\).*?\[([^]]+)\]',s))
 assert deps=={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'}
 assert 'AArch64' in s and 'TEXTREL' not in s and not any(x in s for x in ('es3_test_','scene3_test_'))
 assert all(x in s for x in ('eglSwapBuffers','eglQuerySurface','glBlitFramebuffer','fsync','openat','flock','renameat','syscall'))
 d=path.read_bytes();print(f'PASS actual {len(actual)} exports exact, nonexec stack, 4x16KiB, deps/actual imports/no TEXTREL or test hooks, {len(d)} B SHA256={hashlib.sha256(d).hexdigest()}')
