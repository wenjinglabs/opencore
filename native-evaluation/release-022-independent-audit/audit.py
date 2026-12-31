#!/usr/bin/env python3
"""Independent exact 0.22 release proof, additive to pinned 0.21 binary parsers.
All artifact/source inputs are already-built or separately fetched local files.
No build, signing, upload, install, device access, or network action here.
"""
import argparse,hashlib,importlib.util,json,os,re,stat,struct,subprocess,sys,zipfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
BASE=HERE.parent/'release-021-independent-audit/audit.py'
BASE_SHA='b602102f87cb66d1fc38374c13ad9642c1ce22af7ed386a3f1f4eaba278168cf'
if hashlib.sha256(BASE.read_bytes()).hexdigest()!=BASE_SHA:raise RuntimeError('pinned independent 0.21 parser differs')
spec=importlib.util.spec_from_file_location('_prior_audit',BASE)
prior=importlib.util.module_from_spec(spec);spec.loader.exec_module(prior)
req,sha=prior.req,prior.sha
OLD_LOCAL='9b4612696167e3691a7fe35c4ec9af4711d2cace'
LOCAL='17a198b04473656755be107c873d1ba0a3d351ab'
REMOTE='48f8d53a746dd6edec5626112b262257081c5ace'
TREE='2021529bacda8c4c0c4e50fc8df219af49c9b890'
APK_SHA='944be8dcc2bec22cd6a13c7ce09b44b8bace1b22b92485a2c9cfa1fce37a7c14'
CORE_SHA='2f8623b1551b8c7588f7be7da0c991a8a1c4f92a06f1d11f56bd4eaacc531b61'
ELF_SHA=prior.NEW_NATIVE
NATIVE,TYPED=prior.NATIVE,prior.TYPED
PREF=prior.PREF
ACTS=prior.OLD_ACT+[prior.NEW_ACT]
def archive(path,cap,size,pin):
    # Exact pin before parser; compare its consumed bytes again independently.
    req(sha(prior.read(path,cap))==pin,'exact input archive pin')
    raw,z=prior.zipcheck(path,cap,size)
    req(sha(raw)==pin,'archive changed during audit')
    for f in z.infolist():
        req(f.orig_filename==f.filename and f.filename.isascii(),'exact archive name')
    return raw,z
def manifest_pair(before,after):
    acts=prior.manifest(before,'0.21.0',21)
    old=prior.axml(before);new=prior.axml(after)
    # Compare the complete recursively parsed manifest, changing only the
    # two version attributes; prevents all unapproved component/attribute changes.
    k=(prior.ANDROID,'versionCode');v=(prior.ANDROID,'versionName')
    req(type(new[1].get(k))is int and new[1][k]==22 and new[1].get(v)=='0.22.0','exact 0.22 manifest version')
    old[1][k]=22;old[1][v]='0.22.0'
    req(old==new,'manifest differs beyond exact version attributes')
    return acts
def dex_pair(before,after):
    old=prior.dex(before);new=prior.dex(after)
    req(len(old['classes'])==499 and len(new['classes'])==535 and old['classes']<=new['classes'],'all prior499 classes retained/535 total')
    req(len(old['native'])==74 and old['native']==new['native'],'exact prior74 native prototypes, no additions')
    added=new['classes']-old['classes']
    root='Lio/opencore/voxelpreview/'
    req(len(added)==36 and all(any(x.startswith(root+n)for n in (
        'OriginalScene3DManualActivity$', 'Scene3DInteractive;', 'Scene3DInteractive$', 'Scene3DInteractiveTicker;',
        'Scene3DInteractiveTicker$', 'Scene3DManualSession$Interactive', 'Scene3DTouchInput;', 'Scene3DTouchInput$')) for x in added),'exact interactive DEX class scope')
    return old,new,sorted(added)
def source_verify(repo,sources,z):
    git=prior.git
    req(git(repo,'rev-parse',LOCAL+'^{tree}').decode().strip()==TREE,'exact local selected tree')
    records=git(repo,'ls-tree','-r','-z',LOCAL,'--','native-evaluation').split(b'\0')
    blobs={}
    for r in records:
        if not r:continue
        meta,name=r.split(b'\t',1);mode,kind,oid=meta.split();blobs[name.decode('utf-8')]=(mode,kind,oid.decode())
    text_bytes=0
    for name in sorted(sources):
        mode,kind,oid=blobs[name[7:]];data=z.read(name)
        req(mode in (b'100644',b'100755')and kind==b'blob','committed regular source')
        req(len(data)<=1024*1024 and b'\0'not in data,'bounded textual source');data.decode('utf-8')
        req(hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()==oid,'exact Git source blob')
        req(z.getinfo(name).external_attr>>16==(0o100755 if mode==b'100755'else 0o100644),'exact source mode')
        text_bytes+=len(data)
    p=PREF+'voxel-opt/android/AndroidManifest.xml'
    old=git(repo,'show',OLD_LOCAL+':'+p);new=git(repo,'show',LOCAL+':'+p)
    req(old.count(b'android:versionCode="21"')==old.count(b'android:versionName="0.21.0"')==1,'prior committed source manifest')
    req(old.replace(b'android:versionCode="21"',b'android:versionCode="22"').replace(b'android:versionName="0.21.0"',b'android:versionName="0.22.0"')==new,'committed manifest version-only change')
    return text_bytes
def remote_verify(repo,remote):
    git=prior.git
    req(repo.resolve()!=remote.resolve() and git(remote,'rev-parse','--is-bare-repository').decode().strip()=='true','distinct bare remote proof')
    fetched=prior.read(remote/'FETCH_HEAD',4096).decode('ascii').splitlines()
    req(len(fetched)==1 and fetched[0] in [REMOTE+"\t\t'"+REMOTE+"' of "+url for url in ('https://github.com/wenjinglabs/opencore','https://github.com/wenjinglabs/opencore.git')],'exact public fetch record')
    req(git(remote,'rev-parse','FETCH_HEAD').decode().strip()==REMOTE and git(remote,'rev-parse','FETCH_HEAD^{tree}').decode().strip()==TREE,'actual remote commit/tree')
    req(git(remote,'cat-file','-t','FETCH_HEAD').decode().strip()=='commit','actual remote commit type')
def final(a):
    ar,old=archive(a.old_apk,16*1024*1024,1450599,prior.NEW_APK)
    cr,oldcore=archive(a.old_core,32*1024*1024,1428055,prior.NEW_CORE)
    raw,apk=archive(a.apk,16*1024*1024,1466983,APK_SHA)
    coreraw,core=archive(a.core,32*1024*1024,1428057,CORE_SHA)
    req(set(apk.namelist())==set(old.namelist())==prior.APK_SET,'exact old eight APK members')
    for n in prior.APK_SET:
        if n.startswith('assets/license/'):req(apk.read(n)==old.read(n),'unchanged APK licenses')
    prior.signature_and_alignment(a.old_apk,a.tools);prior.signature_and_alignment(a.apk,a.tools)
    off=prior.local_native_align(raw,apk)
    acts=manifest_pair(old.read('AndroidManifest.xml'),apk.read('AndroidManifest.xml'))
    od,nd,added=dex_pair(old.read('classes.dex'),apk.read('classes.dex'))
    lib=apk.read(NATIVE);typed=core.read(TYPED)
    req(lib==old.read(NATIVE)==core.read(NATIVE)==oldcore.read(NATIVE)and sha(lib)==ELF_SHA and len(lib)==1178160,'exact unchanged shipped native')
    e=prior.elf(lib);t=prior.elf(typed)
    _,approved=prior.approved_inputs(a.repo)
    req(e['exports']==approved==set(nd['native']) and len(e['exports'])==74 and e['needed']==prior.NEEDED,'exact old74 ELF exports and dependencies')
    req({'eglSwapBuffers','eglQuerySurface','glBlitFramebuffer'}<=e['imports'],'existing actual EGL imports')
    req(typed==oldcore.read(TYPED)and sha(typed)==prior.OLD_TYPED and len(t['exports'])==24 and all(x.startswith('tc_')for x in t['exports']),'exact typed ABI24 unchanged')
    sources={n for n in core.namelist()if n.startswith('source/')}
    req(len(sources)==247 and set(core.namelist())==set(oldcore.namelist())==sources|prior.CORE_META,'unchanged exact247 source closure/255 total')
    req(all(core.read(n)==oldcore.read(n)for n in sources|prior.CORE_META-{'README.txt','manifest.json'}),'all native source/header/license/lib bytes unchanged')
    req(core.read('include/typed_core.h')==core.read('source/'+PREF+'typed-core-api/typed_core.h'),'header/source exact')
    for i in core.infolist():
        req(i.date_time==(1980,1,1,0,0,0)and i.compress_type==zipfile.ZIP_DEFLATED and stat.S_ISREG(i.external_attr>>16),'deterministic Core regular member')
    m=prior.loads(core.read('manifest.json'));p=prior.loads(oldcore.read('manifest.json'))
    req(m==dict(p,version='0.22.0',apk_sha256=APK_SHA,source_remote_commit=REMOTE,source_tree=TREE),'exact Core manifest intended release changes only')
    req(m['physical_install_tested']is False,'no physical install claim')
    total=source_verify(a.repo,sources,core)
    remote_verify(a.repo,a.remote_repo)
    rebuild=prior.rebuilds(a.rebuild_dir,sources,core,lib)
    # Prior review used staged canonical compile invocations; here we check the
    # observed already-built output identity, not process attestation.
    return {'status':'ok','version':'0.22.0','version_code':22,'min_sdk':29,'target_sdk':35,'abi':'arm64-v8a','permissions':0,
        'apk_sha256':APK_SHA,'apk_bytes':len(raw),'core_sha256':CORE_SHA,'core_bytes':len(coreraw),'native_sha256':ELF_SHA,'native_bytes':len(lib),
        'signer_sha256':prior.SIGNER,'activities':acts,'manifest_version_only':True,'jni_exports':74,'prior_native_prototypes_unchanged':74,'new_native_prototypes':0,
        'prior_dex_bytes':len(old.read('classes.dex')),'current_dex_bytes':len(apk.read('classes.dex')),'prior_dex_class_names_retained':len(od['classes']),
        'current_dex_classes':len(nd['classes']),'new_dex_class_names':len(added),'interactive_class_scope_only':True,'typed_abi_exports':24,'typed_core_sha256':prior.OLD_TYPED,
        'native_zip_data_offset':off,'arm64_pt_load_16k':e['loads'],'core_source_count':len(sources),'core_source_text_bytes':total,'changed_native_source_count':0,
        'source_local_commit':LOCAL,'source_remote_commit':REMOTE,'source_tree':TREE,'actual_remote_tree_independently_fetched':True,
        'canonical_rebuilds':rebuild,'physical_install_tested':False}
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ('repo','apk','core','old-apk','old-core','tools','remote-repo','rebuild-dir'):
        p.add_argument('--'+k,type=Path,required=True)
    try: print(json.dumps(final(p.parse_args()),indent=2,sort_keys=True))
    except (ValueError,KeyError,TypeError,IndexError,UnicodeError,OSError,struct.error,subprocess.SubprocessError,zipfile.BadZipFile)as e:
        print('independent 0.22 audit rejected: '+type(e).__name__+': '+str(e),file=sys.stderr);return 2
    return 0
if __name__=='__main__':sys.exit(main())
