#!/usr/bin/env python3
"""Future exact .27 Core A/B rebuild from independently extracted final archives.
Not invoked in source-only preparation. Explicit future authorization required;
no APK signing, download, source checkout build, install, or automatic update.
"""
import argparse,json,os,re,signal,stat,subprocess,sys,time,zipfile
from pathlib import Path
import assemble as c
b=c.b
old=c.module(c.N/'release-025-next-core-postpack-rebuild/rebuild.py','24ec24f8631fc0546b88d9454740ddf7acc77e2c9e87d0b9aedaf399de0ff805','old_postpack')

def verify_inputs(a):
    c.req(a.explicit_postpack_rebuild,'explicit future independent postpack rebuild authorization required')
    p,q=c.artifact_path(a.core_a,a.repo),c.artifact_path(a.core_b,a.repo)
    c.req(b.fullhash(a.core_sha)and a.core_sha not in {c.v.PREV_CORE,c.v.g.OLDCORE},'exact distinct new final Core hash')
    c.req(p.resolve()!=q.resolve()and not os.path.samefile(p,q),'two independent final Core input files')
    x,y=b.pin(p,a.core_sha,b.CAP_CORE),b.pin(q,a.core_sha,b.CAP_CORE);c.req(x==y,'two exact equal final Core A/B ZIP bytes')
    out=a.out.resolve();c.req(not out.exists()and not out.is_relative_to(a.repo.resolve())and not out.is_relative_to(c.H),'fresh private output only outside source repo')
    return p,q,x,y,out

def run(a):
    p,q,x,y,out=verify_inputs(a)
    data,m=c.payload(a);ctx=b.pins();src,modes=ctx[1],ctx[2];exports=set(ctx[5].decode().splitlines())
    c.req(len(src)==331 and len(modes)==331 and len(exports)==126,'exact archived native sources and exports')
    rustc=a.rustc.resolve();ndk=a.ndk.resolve();llvm=ndk/'toolchains/llvm/prebuilt/linux-x86_64/bin'
    rv=old.command([rustc,'-V']).strip();cv=old.command([llvm/'clang','--version']).splitlines()[0]
    c.req(rv=='rustc 1.97.0 (2d8144b78 2026-07-07)'and 'clang version 18.0.3' in cv and 'Pkg.Revision = 27.2.12479018' in (ndk/'source.properties').read_text(),'exact previously verified local toolchain versions')
    out.mkdir(mode=0o700);jobs=[];result=[]
    try:
        for tag,core,raw in [('A',p,x),('B',q,y)]:
            d=out/tag;d.mkdir(mode=0o700);ex=d/'extracted';ex.mkdir(mode=0o700)
            # Exact independently verified candidate archive bytes, independent
            # fresh extraction, no checkout/input object reuse.
            b.verify_data(raw,data,ex);old.verify_source(ex,src,modes)
            dest=d/'arm';dest.mkdir(mode=0o700);home=d/'home';home.mkdir(mode=0o700);tmp=d/'tmp';tmp.mkdir(mode=0o700)
            env={'PATH':'/usr/bin:/bin','HOME':str(home),'TMPDIR':str(tmp),'LC_ALL':'C','TZ':'UTC','PYTHONDONTWRITEBYTECODE':'1','RUSTC':str(rustc),'NDK':str(ndk),'GIT_ALLOW_PROTOCOL':'','GIT_NO_LAZY_FETCH':'1','GIT_TERMINAL_PROMPT':'0'}
            builder=ex/'source/native-evaluation/voxel-opt/native/build.sh'
            c.req(old.sha(builder)==src['native-evaluation/voxel-opt/native/build.sh']and stat.S_IMODE(builder.stat().st_mode)==0o755,'exact extracted executable build script')
            log=(d/'build.log').open('wb');start=time.monotonic_ns()
            try:pro=subprocess.Popen(['bash',str(builder),str(dest)],cwd=ex/'source',env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
            except BaseException:log.close();raise
            jobs.append((tag,core,raw,ex,dest,log,start,pro))
        for tag,core,raw,ex,dest,log,start,pro in jobs:
            rc=pro.wait(timeout=720);log.close();c.req(rc==0,'actual independent extracted build exit0')
            old.verify_source(ex,src,modes);c.req(b.pin(core,a.core_sha,b.CAP_CORE)==raw,'final archive unmodified')
            lib=dest/'libvoxelpreview.so';actual=b.pin(lib,c.v.NATIVE,4*b.CAP_FILE)
            c.req(len(actual)==b.SIZE and actual==(ex/b.NP).read_bytes(),'actual rebuilt exact shipped native bytes')
            ars={n:b.sha(b.read(dest/n,32*b.CAP_FILE)) for n in old.ARCHIVES};ef=old.elf(lib,llvm,exports)
            result.append({'tag':tag,'core_sha256':a.core_sha,'native_sha256':c.v.NATIVE,'native_bytes':len(actual),'source_files':331,'source_executable_count':44,'postbuild_source_exact':True,'exact_shipped_native_bytes':True,'elf':ef,'archive_sha256':ars,'compiler_wall_ns':time.monotonic_ns()-start,'exit_code':rc})
        c.req(len(result)==2 and result[0]['archive_sha256']==result[1]['archive_sha256']and (out/'A/arm/libvoxelpreview.so').read_bytes()==(out/'B/arm/libvoxelpreview.so').read_bytes(),'actual A/B exact native plus all static archives/rlib')
        earlier={}
        for line in (old.PIN/'arm-artifacts.sha256').read_text().splitlines():
            h,n=line.split(maxsplit=1)
            if n.startswith('separate/')and n.removeprefix('separate/')in old.ARCHIVES:earlier[n.removeprefix('separate/')]=h
        c.req(len(earlier)==6 and all(result[0]['archive_sha256'][k]==v for k,v in earlier.items()),'six compiled archives exact prior approved native A')
        report={'status':'pass','scope':'actual_same_next_027_postpack_two_independent_extracted_core_archives_not_phone','core_sha256':a.core_sha,'apk_sha256':m['apk_sha256'],'review_sha256':m['review_sha256'],'source_tree':c.TREE,'source_remote_commit':c.REMOTE,'native_sha256':c.v.NATIVE,'native_bytes':b.SIZE,'source_count':331,'source_executable_count':44,'two_actual_independent_rebuilds':True,'all_rebuilt_archives_equal':True,'all_six_static_archives_match_previous_source_build':True,'rustc_version':rv,'ndk_version':'r27c 27.2.12479018','clang_version':cv,'physical_install_tested':False,'runs':result}
        (out/'proof.json').write_bytes(b.canonical(report));return report
    finally:
        for tag,core,raw,ex,dest,log,start,pro in jobs:
            if pro.poll()is None:
                try:os.killpg(pro.pid,signal.SIGTERM);pro.wait(timeout=5)
                except (OSError,subprocess.TimeoutExpired):
                    try:os.killpg(pro.pid,signal.SIGKILL)
                    except OSError:pass
                    pro.wait()
            if not log.closed:log.close()

def main():
    ap=argparse.ArgumentParser(description=__doc__);c.arguments(ap,True)
    for n in ('core-a','core-b','out','rustc','ndk'):ap.add_argument('--'+n,type=Path,required=True)
    ap.add_argument('--core-sha',required=True);ap.add_argument('--explicit-postpack-rebuild',action='store_true');a=ap.parse_args()
    try:print(json.dumps(run(a),indent=2,sort_keys=True))
    except (ValueError,KeyError,TypeError,OSError,RuntimeError,UnicodeError,zipfile.BadZipFile,subprocess.SubprocessError)as e:print('Next .27 postpack not passed: '+type(e).__name__+': '+str(e),file=sys.stderr);return 2
    return 0
if __name__=='__main__':raise SystemExit(main())
