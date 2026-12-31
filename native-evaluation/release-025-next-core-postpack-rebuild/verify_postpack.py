#!/usr/bin/env python3
"""Independent verification of actual postpack compiler outputs (no rebuild)."""
import argparse,hashlib,json,re,stat,subprocess,zipfile
from pathlib import Path
H=Path(__file__).resolve().parent;P=H.parent/'voxel-opt/release-025-native-preparation/results'
CORE='6ff671a84234a031c35ff4f8f2937b52b98cc6cbf7213636277c3d809833d6d9';NATIVE='8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643';NP='lib/arm64-v8a/libvoxelpreview.so'
def sha(p):
 with Path(p).open('rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
def dh(b):return hashlib.sha256(b).hexdigest()
def rows(p):return {n:v for v,n in (l.split(maxsplit=1)for l in p.read_text().splitlines())}
def verify_elf(path,llvm,expected):
 t=subprocess.check_output([str(llvm/'llvm-readelf'),'-h','-l','-d',str(path)],text=True)
 assert re.search(r'Class:\s+ELF64',t)and re.search(r'Type:\s+DYN',t)and re.search(r'Machine:\s+AArch64',t)
 loads=[l.split()for l in t.splitlines()if re.match(r'^\s+LOAD\s+',l)];assert len(loads)==4
 for l in loads:
  f=''.join(l[6:-1]);assert l[-1]=='0x4000'and 'R'in f and not ('W'in f and 'E'in f)
 stack=[l.split()for l in t.splitlines()if re.match(r'^\s+GNU_STACK\s+',l)];assert len(stack)==1 and ''.join(stack[0][6:-1])=='RW'
 deps=set(re.findall(r'Shared library: \[([^]]+)\]',t));assert deps=={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'} and not any(x in t for x in ('TEXTREL','(RPATH)','(RUNPATH)'))
 syms={l.split()[-1]for l in subprocess.check_output([str(llvm/'llvm-nm'),'--dynamic','--defined-only',str(path)],text=True).splitlines()};assert syms==expected and len(syms)==126
 return {'exact_jni_exports':126,'pt_loads':4,'load_align':16384,'no_writable_executable_load':True,'nonexec_stack':True,'true_dependencies':sorted(deps)}
def main():
 ap=argparse.ArgumentParser(description=__doc__)
 for n in ('core-a','core-b','proof-dir','ndk'):ap.add_argument('--'+n,type=Path,required=True)
 a=ap.parse_args();assert sha(a.core_a)==sha(a.core_b)==CORE and a.core_a.read_bytes()==a.core_b.read_bytes()
 src=rows(P/'separate-source-331.sha256');modes={n:int(v,8)for n,v in rows(P/'source-331.modes').items()}
 assert len(src)==331 and set(src)==set(modes)and sum(v==0o755 for v in modes.values())==44
 assert sha(P/'separate-source-331.sha256')=='5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d' and sha(P/'source-331.modes')=='bd7d9076727a467a904d47ea322be18206241ad522cb1cb5fc989b10ff287ac8'
 expected=set((P/'exports126.txt').read_text().splitlines());llvm=a.ndk.resolve()/'toolchains/llvm/prebuilt/linux-x86_64/bin'
 previous={n.removeprefix('separate/'):v for n,v in rows(P/'arm-artifacts.sha256').items()if n.startswith('separate/')and n.endswith('.a')};assert len(previous)==6
 arlist=set(previous)|{'libtyped_core_safe.rlib'}
 proof=json.loads((a.proof_dir/'proof.json').read_text());assert proof['status']=='pass'and proof['two_actual_independent_rebuilds']is True
 result=[]
 for tag,core in [('A',a.core_a),('B',a.core_b)]:
  d=a.proof_dir/tag;ex=d/'extracted';source=ex/'source';arm=d/'arm';lib=arm/'libvoxelpreview.so'
  actual=set()
  for p in source.rglob('*'):
   assert not p.is_symlink()
   if p.is_dir():continue
   n=p.relative_to(source).as_posix();assert n in src and stat.S_ISREG(p.stat().st_mode)and sha(p)==src[n]and stat.S_IMODE(p.stat().st_mode)==modes[n];actual.add(n)
  assert actual==set(src)
  with zipfile.ZipFile(core)as z:
   assert len(z.namelist())==339 and z.testzip()is None
   for n,h in src.items():
    i=z.getinfo('source/'+n);assert dh(z.read(i))==h and i.external_attr>>16==stat.S_IFREG|modes[n] and (source/n).read_bytes()==z.read(i)
   packed=z.read(NP)
   assert sha(ex/NP)==dh(packed)==NATIVE and lib.read_bytes()==packed and len(packed)==1873544
  ars={n:sha(arm/n)for n in arlist};assert all(ars[k]==v for k,v in previous.items())
  result.append({'run':tag,'native_sha256':sha(lib),'native_bytes':lib.stat().st_size,'exact_shipped_bytes':True,'source_count':331,'source_modes_exact':True,'archive_sha256':ars,'elf':verify_elf(lib,llvm,expected)})
 assert result[0]['archive_sha256']==result[1]['archive_sha256']and (a.proof_dir/'A/arm/libvoxelpreview.so').read_bytes()==(a.proof_dir/'B/arm/libvoxelpreview.so').read_bytes()
 print(json.dumps({'status':'pass','scope':'independent_actual_postpack_rebuild_output_verifier','actual_core_sha256':CORE,'native_sha256':NATIVE,'source_files':331,'executable_sources':44,'actual_distinct_builds':2,'six_static_archives_match_previous':True,'all_seven_archive_outputs_A_B_equal':True,'physical_install_tested':False,'runs':result},sort_keys=True))
if __name__=='__main__':main()
