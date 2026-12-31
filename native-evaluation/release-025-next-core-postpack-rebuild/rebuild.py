#!/usr/bin/env python3
"""Independent ARM64 source rebuild from the two actual reviewed Next Core ZIPs.
No APK signing, network fetch, prior object reuse, source checkout build, or install.
"""
import argparse,hashlib,json,os,re,stat,subprocess,sys,time,zipfile
from pathlib import Path,PurePosixPath
H=Path(__file__).resolve().parent;REPO=H.parents[1]
PIN=H.parent/'voxel-opt/release-025-native-preparation/results'
CORE='6ff671a84234a031c35ff4f8f2937b52b98cc6cbf7213636277c3d809833d6d9';NATIVE='8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643'
CLOSURE='5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d'
MODES='bd7d9076727a467a904d47ea322be18206241ad522cb1cb5fc989b10ff287ac8'
EXPORTS='5ce0482733ebdade87138e06a2cadc5814b3efe8ac39da990de0b16280f6ea0c'
APK='8adf7c93378814772dbab601eb2548287f2ae6eb3ccba0f8a66355f69d0ab341';AUDIT='7848850aad0d9d5e1b00e07797b71c9a1c6d570b044479e8b3b8a49dc5710290';REVIEW='b2e1cddd7fd57fe3334bbe03f50bb1271b853f5df723ba0ff834faf478b6bdbf'
TREE='ef2da9ca2f171fca11cf5cfc2869f436e0c7c4af';REMOTE='3eab13ec44eb31b991b7e64b167fbb340d60085b'
MENTRIES={'README.txt','manifest.json','lib/arm64-v8a/libvoxelpreview.so','lib/arm64-v8a/libtyped_core.so','include/typed_core.h','licenses/Rust-LICENSE-APACHE','licenses/Rust-LICENSE-MIT','licenses/Rust-COPYRIGHT-library.html'}
ARCHIVES=['libvoxelpreview.a','libstreaming_preview.a','libeditable_streaming.a','libscene3_preview.a','libeditable_scene3d.a','libfinite_scene3d.a','libtyped_core_safe.rlib']
def req(ok,message):
 if not ok:raise ValueError(message)
def digest(b):return hashlib.sha256(b).hexdigest()
def sha(path):
 with Path(path).open('rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
def regular(path):
 p=Path(path);return stat.S_ISREG(p.lstat().st_mode)and not p.is_symlink()
def safe(n):
 return n==PurePosixPath(n).as_posix()and not n.startswith('/') and '\\'not in n and all(x not in ('','.','..') for x in n.split('/')) and not any(ord(x)<32 or ord(x)==127 for x in n)
def load_manifest(p,want,mode=False):
 req(sha(p)==want,'immutable expected manifest: '+p.name)
 rows={}
 for l in p.read_text().splitlines():
  v,n=l.split(maxsplit=1);req(safe(n)and n.startswith('native-evaluation/')and n not in rows,'expected manifest entry')
  if mode:req(v in ('644','755'),'source mode');rows[n]=int(v,8)
  else:req(re.fullmatch('[0-9a-f]{64}',v) is not None,'source digest');rows[n]=v
 return rows
def verify_source(root,src,modes):
 d=root/'source';actual={}
 for p in d.rglob('*'):
  req(not p.is_symlink(),'source symlink refused')
  if p.is_dir():continue
  req(regular(p),'regular expected source only');n=p.relative_to(d).as_posix();req(n in src,'extra source leaf')
  req(sha(p)==src[n]and stat.S_IMODE(p.stat().st_mode)==modes[n],'exact source bytes/mode: '+n)
  actual[n]=True
 req(set(actual)==set(src),'complete exact331 source closure')
def extract(core,root,src,modes):
 req(regular(core)and core.name=='OpenCoreNativeCoreNext-0.25.0-arm64.zip' and core.stat().st_size==1965437 and sha(core)==CORE,'exact final reviewed Core pin')
 root.mkdir(mode=0o700)
 with zipfile.ZipFile(core)as z:
  infos=z.infolist();expected=MENTRIES|{'source/'+n for n in src}
  req(len(infos)==339 and set(z.namelist())==expected and len(z.namelist())==len(set(z.namelist())) and not z.comment and sum(i.file_size for i in infos)<=32*1024*1024,'exact regular bounded core339')
  req(z.testzip()is None,'archive CRC')
  for i in infos:
   n=i.filename;req(i.orig_filename==n and safe(n)and not i.is_dir()and stat.S_IFMT(i.external_attr>>16)==stat.S_IFREG and not (i.flag_bits&1),'regular ZIP member')
   mode=modes[n[len('source/'):]] if n.startswith('source/')else 0o644
   req(i.external_attr>>16==(stat.S_IFREG|mode)and i.date_time==(1980,1,1,0,0,0)and not i.extra and not i.comment,'exact ZIP metadata')
   b=z.read(i)
   if n.startswith('source/'):req(digest(b)==src[n[len('source/'):]],'exact source ZIP bytes')
   p=root/n;p.parent.mkdir(parents=True,exist_ok=True)
   with p.open('xb')as f:f.write(b)
   p.chmod(mode);req(sha(p)==digest(b),'extracted member exact')
 manifest=json.loads((root/'manifest.json').read_text())
 req(manifest['state']=='review_bound_next_test' and manifest['application_id']=='io.opencore.voxelpreview.next' and manifest['version']=='0.25.0' and manifest['native_archive_layout']=='separate' and manifest['native_source_count']==331 and manifest['native_executable_count']==44 and manifest['native_closure_sha256']==CLOSURE and manifest['native_modes_sha256']==MODES and manifest['native_exports_sha256']==EXPORTS and manifest['preview_lib_sha256']==NATIVE and manifest['native_rebuild_sha256']==NATIVE and manifest['apk_sha256']==APK and manifest['apk_audit_sha256']==AUDIT and manifest['review_sha256']==REVIEW and manifest['source_tree']==TREE and manifest['source_remote_tree']==TREE and manifest['source_remote_commit']==REMOTE and manifest['physical_install_tested']is False,'exact final reviewed source/native/artifact binding')
 req(sha(root/'lib/arm64-v8a/libvoxelpreview.so')==NATIVE,'core native pin')
 req(sha(root/'lib/arm64-v8a/libtyped_core.so')=='69b7ef51aed687e831d659a8806184628df84f5d398d0342a026c655d9dce14a','prior typed pin')
 verify_source(root,src,modes)
 req(sha(core)==CORE,'original final Core unchanged')
def command(args,env=None):
 return subprocess.run([str(x)for x in args],check=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,env=env,timeout=120).stdout
def elf(path,llvm,expected):
 txt=command([llvm/'llvm-readelf','-h','-l','-d','--dyn-syms',path]);symbols={l.split()[-1]for l in command([llvm/'llvm-nm','--dynamic','--defined-only',path]).splitlines()}
 loads=re.findall(r'^\s+LOAD\s+.*',txt,re.M)
 deps=set(re.findall(r'Shared library: \[([^]]+)\]',txt));wanted={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'}
 req('AArch64'in txt and re.search(r'Type:\s+DYN',txt)and len(loads)==4 and all(l.endswith('0x4000')and not re.search(r'\bRW E\b',l)for l in loads),'ELF64 AArch64 DYN four 16KiB mappings')
 req('TEXTREL'not in txt and not re.search(r'\((?:RUNPATH|RPATH)\)',txt) and re.search(r'GNU_STACK.*\bRW\b',txt)and not re.search(r'GNU_STACK.*\bRWE\b',txt),'non-executable stack, no textrel/search path')
 req(deps==wanted and symbols==expected and len(symbols)==126,'exact deps and JNI exports')
 return {'jni_exports':len(symbols),'pt_load_count':len(loads),'pt_load_alignment':16384,'stack_nonexecutable':True,'dependencies':sorted(deps)}
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('core-a','core-b','out','rustc','ndk'):p.add_argument('--'+n,type=Path,required=True)
 a=p.parse_args();out=a.out.resolve();req(not out.exists()and not out.is_relative_to(REPO.resolve()),'fresh private scratch only');out.mkdir(mode=0o700)
 try:
  req(a.core_a.resolve()!=a.core_b.resolve()and not os.path.samefile(a.core_a,a.core_b),'independent Core archive input files')
  src=load_manifest(PIN/'separate-source-331.sha256',CLOSURE);modes=load_manifest(PIN/'source-331.modes',MODES,True);req(set(src)==set(modes)and len(src)==331 and sum(v==0o755 for v in modes.values())==44,'source/mode331')
  req(sha(PIN/'exports126.txt')==EXPORTS,'JNI export manifest pin');exports=set((PIN/'exports126.txt').read_text().splitlines());req(len(exports)==126,'exact JNI count')
  rustc=a.rustc.resolve();ndk=a.ndk.resolve();llvm=ndk/'toolchains/llvm/prebuilt/linux-x86_64/bin'
  rv=command([rustc,'-V']).strip();cv=command([llvm/'clang','--version']).splitlines()[0]
  req(rv=='rustc 1.97.0 (2d8144b78 2026-07-07)'and 'clang version 18.0.3' in cv and 'Pkg.Revision = 27.2.12479018' in (ndk/'source.properties').read_text(),'verified previously locked Rust/NDK versions')
  jobs=[]
  for tag,core in [('A',a.core_a),('B',a.core_b)]:
   d=out/tag;d.mkdir(mode=0o700);ex=d/'extracted';extract(core,ex,src,modes);dest=d/'arm';dest.mkdir(mode=0o700)
   # Compiler inputs solely this extracted Core source tree and the
   # previously verified local toolchain; no precompiled objects reused.
   # Minimal environment/home/tmp prevents accidental user config access.
   home=d/'home';tmp=d/'tmp';home.mkdir(mode=0o700);tmp.mkdir(mode=0o700)
   env={'PATH':'/usr/bin:/bin','HOME':str(home),'TMPDIR':str(tmp),'LC_ALL':'C','TZ':'UTC','PYTHONDONTWRITEBYTECODE':'1','RUSTC':str(rustc),'NDK':str(ndk)}
   builder=ex/'source/native-evaluation/voxel-opt/native/build.sh'
   req(sha(builder)==src['native-evaluation/voxel-opt/native/build.sh']and stat.S_IMODE(builder.stat().st_mode)==0o755,'exact executable extracted canonical build')
   log=(d/'build.log').open('wb');t=time.monotonic_ns()
   pro=subprocess.Popen(['bash',str(builder),str(dest)],cwd=ex/'source',env=env,stdout=log,stderr=subprocess.STDOUT)
   jobs.append((tag,core,d,ex,dest,log,t,pro))
   print('started independent post-pack native build',tag,flush=True)
  result=[]
  failed=False
  for tag,core,d,ex,dest,log,t,pro in jobs:
   rc=pro.wait(timeout=720);log.close();wall=time.monotonic_ns()-t
   print('post-pack native build exit',tag,rc,flush=True)
   if rc!=0:failed=True;continue
   verify_source(ex,src,modes);req(sha(core)==CORE,'original final archive unchanged')
   lib=dest/'libvoxelpreview.so';req(regular(lib)and lib.stat().st_size==1873544 and sha(lib)==NATIVE and lib.read_bytes()==(ex/'lib/arm64-v8a/libvoxelpreview.so').read_bytes(),'actual rebuilt lib exact shipped bytes')
   ef=elf(lib,llvm,exports)
   ars={}
   for n in ARCHIVES:
    req(regular(dest/n),'fresh rebuilt input archive');ars[n]=sha(dest/n)
   result.append({'tag':tag,'core_sha256':sha(core),'source_files':331,'source_executable_count':44,'postbuild_source_exact':True,'native_bytes':lib.stat().st_size,'native_sha256':sha(lib),'exact_shipped_native_bytes':True,'elf':ef,'archive_sha256':ars,'compiler_build_wall_ns':wall,'exit_code':rc})
  req(not failed and len(result)==2,'both actual source rebuilds must exit0')
  req(result[0]['archive_sha256']==result[1]['archive_sha256']and (out/'A/arm/libvoxelpreview.so').read_bytes()==(out/'B/arm/libvoxelpreview.so').read_bytes(),'independent actual A/B all archive and DSO bytes equal')
  # Compare both rebuilds to earlier reviewed separate native source proof,
  # not used as compiler inputs.
  earlier={}
  for l in (PIN/'arm-artifacts.sha256').read_text().splitlines():
   v,n=l.split(maxsplit=1)
   if n.startswith('separate/')and n.removeprefix('separate/') in ARCHIVES:earlier[n.removeprefix('separate/')]=v
  req(len(earlier)==6 and all(result[0]['archive_sha256'][k]==v for k,v in earlier.items()),'all six static archives match prior approved native A proof')
  report={'status':'pass','scope':'actual_postpack_rebuild_from_two_independently_extracted_final_review_bound_core_archives','core_sha256':CORE,'native_sha256':NATIVE,'native_bytes':1873544,'source_count':331,'source_executable_count':44,'two_actual_independent_rebuilds':True,'all_rebuilt_archives_equal':True,'all_six_static_archives_match_previous_source_build':True,'rustc_version':rv,'ndk_version':'r27c 27.2.12479018','clang_version':cv,'toolchain_assumption':'same previously verified local official Rust/NDK artifacts; no download, no source checkout compiler inputs or prior object reuse; minimal private HOME/TMPDIR; build tools host PATH only','physical_install_tested':False,'runs':result}
  (out/'proof.json').write_text(json.dumps(report,indent=2,sort_keys=True)+'\n')
  print(json.dumps(report,sort_keys=True));return 0
 except (ValueError,KeyError,TypeError,OSError,RuntimeError,UnicodeError,zipfile.BadZipFile,subprocess.SubprocessError)as e:
  print('postpack rebuild not passed: '+type(e).__name__+': '+str(e),file=sys.stderr);return 2
if __name__=='__main__':sys.exit(main())
