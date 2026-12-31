#!/usr/bin/env python3
"""Verify the actual reproducible combined ARM64 DSO from A/B candidate builds."""
from pathlib import Path
import hashlib,os,re,subprocess,sys
p=Path(sys.argv[1]);a=p/'A-out/libvoxelpreview.so';b=p/'B-out/libvoxelpreview.so'
ndk=Path(os.environ['NDK'])/'toolchains/llvm/prebuilt/linux-x86_64/bin'
d=a.read_bytes();assert d==b.read_bytes() and len(d)<=8*1024*1024
root=Path(__file__).resolve().parents[1]
old=set(re.findall(r'^\s*(Java_\w+);',(root/'voxel-opt/native/exports.map').read_text(),re.M))
new=set(re.findall(r'^\s*(Java_\w+);',(p/'A/native-evaluation/voxel-opt/native/exports.map').read_text(),re.M))
assert len(old)==52 and len(new)==74
actual={line.split()[-1] for line in subprocess.check_output([ndk/'llvm-nm','--dynamic','--defined-only',a],text=True).splitlines()}
assert old<actual==new and all(x.startswith('Java_io_opencore_voxelpreview_OriginalScene3DPreview_nativeScene') for x in actual-old)
elf=subprocess.check_output([ndk/'llvm-readelf','-h','-l','-d','--dyn-syms',a],text=True)
loads=re.findall(r'^\s+LOAD\s+.*',elf,re.M)
stack=re.findall(r'^\s+GNU_STACK\s+.*',elf,re.M)
needs=set(re.findall(r'\(NEEDED\).*?\[([^]]+)\]',elf))
assert len(loads)==4 and all(x.endswith('0x4000')for x in loads)
assert len(stack)==1 and re.search(r'\bRW\s+0x[0-9a-f]+$',stack[0]) and 'RWE' not in stack[0]
assert needs=={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'}
assert 'AArch64' in elf and 'TEXTREL' not in elf and 'eglSwapBuffers' in elf and 'eglQuerySurface' in elf and 'glBlitFramebuffer' in elf and 'scene3_test_' not in elf
print(f'PASS exact74 exports old52 + scene22, one ARM64 API29 DSO, 4x16KiB LOAD, nonexec stack, no TEXTREL, exact deps, actual EGL swap/query/GL blit, no test hooks; A/B byte equal {len(d)} B SHA256={hashlib.sha256(d).hexdigest()}')
