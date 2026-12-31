#!/usr/bin/env python3
"""Source-only prospective same-package .27 Next update gate.
Read-only exact previous, prospective source, and future signed audit gates.
No signing, key access, install, migration or network. Future unsigned
assembly source route requires exact approval and explicit authorization.
"""
import argparse,copy,hashlib,importlib.util,json,os,re,stat,struct,subprocess,sys,tempfile,types,xml.etree.ElementTree as ET,zipfile
from pathlib import Path
H=Path(__file__).resolve().parent;N=H.parent
# Local-only Git proof; do not trigger transport/promisor object fetch.
os.environ['GIT_ALLOW_PROTOCOL']='';os.environ['GIT_NO_LAZY_FETCH']='1';os.environ['GIT_TERMINAL_PROMPT']='0'
P=N/'release-026-next-update-gate/gate.py'
if hashlib.sha256(P.read_bytes()).hexdigest()!='32c806c81cc8f24a496ce46ec7785acb045d2da878680fe2e1bc5681d0c020a2':raise RuntimeError('exact prior gate differs')
sp=importlib.util.spec_from_file_location('update026',P);u=importlib.util.module_from_spec(sp);sp.loader.exec_module(u)
g=u.g;p=u.p;req=u.req;sha=u.sha;A=u.A;X=u.X;PKG=u.PKG;LABEL=u.LABEL
PREV_APK='b4a3e3a9dddd815e919ddf2a84db089de10242f4c859fd293fd35e5957c14fa4';PREV_CORE='b9f13acbe501b93cacedadd54a25cb00ee1447d12a3902ba1f91a6968517eac5'
PREV_CERT=u.PREV_CERT;PREV_KEY=u.PREV_PUBLIC_KEY;PREV_AUDIT='b9ecab516a12e5e043f51822c20ebed63f63522c00ee65d1a17ad0ac55887321'
PREV_ORIGINAL=u.CANDIDATE_MANIFEST;PREV_NEXT='20cc7c7b63b41f87ff5c544f09d0cf70017d9c8c322a62207327c50719ce6bef';PREV_AXML=u.NEXT_AXML;RESOURCES=u.RESOURCES
PREV_JAVA='b7346319a913d30329f4d8b5b00902ce07de22e63a10c63e020b8817c067b2de';PREV_DEX='ac1b51a08d35681095ce543bf432308712b4234cae81c3a105fd082118ce9566';PREV_CLASS='0b94c9a7f71ca9d8c354cbfbee6d16821902c9cef35691ed2c56d59642b9b644'
PREV_REVIEW='116f272ae261b749526fb0fe8dda885210a9b8445e8cd09500f6194353f05fb9';PREV_LOCAL='b6b356e153dfa37c1ab32e09f7b16fe8c97c0512';PREV_REMOTE='80ba47d884677b0bed21fe47ac6cbe92a7079649';PREV_TREE='68d0d2e08b53a325efe0daef63d7d81daa7a3f81'
NATIVE=u.NATIVE;CLOSURE=u.CLOSURE;MODES=u.MODES;EXPORTS=u.EXPORTS
ORIGINAL='670c0c1ba1a66228c45adaeed5c7527aa767911802df82fa2f07124aab65825f'
# Filled once by independent manifest-only AAPT2 probe; reviewed exact bytes
# required before any future signed artifact verification.
NEXT_AXML='ef1b04eeef960be532de55fc36165edd4a5133492ba7fbbe4a22dc0b3860c10b'
VERSION='0.27.0';NEW_ROOT='FiniteContinuousMetrics';JAVA_PREFIX=u.JAVA_PREFIX
CHANGED_ROOTS={'FiniteScene3DManualActivity','FiniteScene3DInteractiveTicker','ManualFeedback','FeedbackPanel'};NESTED_CHANGED={'FiniteScene3DManualActivity','FiniteScene3DInteractiveTicker'}
REVIEW_KEYS={'schema_version','package','version','mode','source_manifest_sha256','java_list_sha256','dex_sha256','dex_bytes','dex_classlist_sha256','dex_class_count','native_sha256','native_closure_sha256','native_modes_sha256','native_exports_sha256','source_commit','source_tree','source_remote_commit','source_remote_tree','previous_apk_sha256','previous_core_sha256','signer_sha256','signer_public_key_sha256'}

def previous(a):
    # .24 original and prior .25 Next are still actual exact and immutable.
    old_args=types.SimpleNamespace(old24_apk=a.old24_apk,old24_core=a.old24_core,prev_apk=a.prev25_apk,prev_core=a.prev25_core,tools=a.tools,native=a.native,native_rebuild_b=a.native_rebuild_b,native_stage=a.native_stage)
    z25,c25,d25,e25,old_core=u.previous(old_args);lib=u.native_unchanged(old_args,c25,old_core,d25,e25)
    raw,z=p.zipcheck(a.prev26_apk,16*1024*1024,2261607);req(sha(raw)==PREV_APK and set(z.namelist())==p.APK_SET,'exact previous .26 signed Next APK')
    cr,cz=p.zipcheck(a.prev26_core,32*1024*1024,1965674);req(sha(cr)==PREV_CORE and set(cz.namelist())==set(c25.namelist())and len(cz.namelist())==339,'exact previous .26 Core')
    d=p.dex(z.read('classes.dex'));req(sha(z.read('classes.dex'))==PREV_DEX and len(z.read('classes.dex'))==819488 and len(d['classes'])==749 and len(d['native'])==126 and d['native']==d25['native']and d25['classes']<=d['classes'],'prior exact .26 DEX and unchanged126 JVM prototypes')
    classes=g.pin(N/'release-026-class-allowlist/reviewed-full-dex-classes.txt',PREV_CLASS,131072).decode('ascii').splitlines();req(classes==sorted(set(classes))and set(classes)==d['classes'],'exact reviewed previous .26 class list')
    req(z.read(p.NATIVE)==lib==cz.read(p.NATIVE)and p.elf(lib)==e25,'exact previous native/APK/Core/A+B')
    req(sha(z.read('AndroidManifest.xml'))==PREV_AXML and u.binary_manifest(z25.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'))==9,'exact previous .26 same-package AXML')
    req(z.read('resources.arsc')==z25.read('resources.arsc') and sha(z.read('resources.arsc'))==RESOURCES,'exact unchanged resources')
    for n in p.APK_SET:
        if n.startswith('assets/license/'):req(z.read(n)==z25.read(n),'exact unchanged licenses')
    for n in cz.namelist():
        if n not in {'README.txt','manifest.json'}:req(cz.read(n)==c25.read(n) and cz.getinfo(n).external_attr==c25.getinfo(n).external_attr,'exact prior .26 Core source/lib/typed/license bytes and modes')
    req(len(p.elf(cz.read(p.TYPED))['exports'])==24 and sha(cz.read(p.TYPED))==p.OLD_TYPED,'prior typed ABI24')
    cm=p.loads(cz.read('manifest.json'));want={'schema_version':3,'state':'review_bound_same_next_update','version':'0.26.0','previous_version':'0.25.0','application_id':PKG,'apk_sha256':PREV_APK,'apk_audit_sha256':PREV_AUDIT,'source_commit':PREV_LOCAL,'source_remote_commit':PREV_REMOTE,'source_tree':PREV_TREE,'source_remote_tree':PREV_TREE,'signer_sha256':PREV_CERT,'signer_public_key_sha256':PREV_KEY,'review_sha256':PREV_REVIEW,'reviewed_dex_sha256':PREV_DEX,'reviewed_java_list_sha256':PREV_JAVA,'reviewed_dex_classlist_sha256':PREV_CLASS,'native_rebuild_sha256':NATIVE,'native_source_count':331,'native_executable_count':44,'previous_apk_sha256':u.PREV_APK,'previous_core_sha256':u.PREV_CORE,'same_next_signer':True,'native_unchanged':True,'physical_install_tested':False,'data_migration':False,'upgrade_0_24':False,'apk_resources_sha256':RESOURCES}
    req(all(type(cm.get(k))is type(v)and cm[k]==v for k,v in want.items()),'exact previous .26 Core review/native/previous family binding')
    u.exact_next_signer(p.cmd(a.tools/'apksigner','verify','--verbose','--print-certs',a.prev26_apk).decode());p.cmd(a.tools/'zipalign','-c','-P','16','4',a.prev26_apk);p.local_native_align(raw,z)
    req(p.cmd(a.tools/'aapt2','dump','permissions',a.prev26_apk).decode().strip()=='package: '+PKG,'actual previous Next no perms')
    immutable_prior(a)
    return z,cz,d,lib

def immutable_prior(a):
    for path,h,cap in [(a.old24_apk,g.OLDAPK,16*1024*1024),(a.old24_core,g.OLDCORE,32*1024*1024),(a.prev25_apk,u.PREV_APK,16*1024*1024),(a.prev25_core,u.PREV_CORE,32*1024*1024),(a.prev26_apk,PREV_APK,16*1024*1024),(a.prev26_core,PREV_CORE,32*1024*1024)]:req(sha(g.read(path,cap))==h,'exact original and previously signed Next artifacts unchanged')

def original_manifest(before,candidate):
    req(sha(before)==PREV_ORIGINAL and candidate==u.version_bytes(before,('26','0.26.0'),('27',VERSION))and sha(candidate)==ORIGINAL,'exact original-ID version-only manifest27')
    r=g.xml(candidate);req(r.get('package')==g.OLD and len(r.find('application'))==9,'same original-ID component manifest');return r

def next_manifest(before,candidate):
    original_manifest(before,candidate)
    previous25=g.pin(N/'release-026-next-update-gate/previous-025-original-manifest.xml',u.PREV_ORIGINAL_MANIFEST,16384)
    prior=u.next_manifest(previous25,before);req(sha(prior)==PREV_NEXT,'exact prior transformed Next original namespace');after=u.version_bytes(prior,('26','0.26.0'),('27',VERSION));r=g.xml(after)
    req(r.get('package')==PKG and r.get(X+'versionCode')=='27'and r.get(X+'versionName')==VERSION,'same .next monotonic update version');return after

def binary_manifest(previous,candidate):
    req(sha(previous)==PREV_AXML,'exact actual prior signed AXML')
    want=copy.deepcopy(p.axml(previous));req(want[1][(None,'package')]==PKG and type(want[1][(A,'versionCode')])is int and want[1][(A,'versionCode')]==26,'prior exact Next package/version');want[1][(A,'versionCode')]=27;want[1][(A,'versionName')]=VERSION
    req(g.exact(want,p.axml(candidate)),'full typed binary manifest version-only, same package/9 activity/perms')
    req(sha(candidate)==NEXT_AXML,'exact independently linked version27 binary manifest pin')
    return 9

def source_shape(root):
    prev=u.java_hashlist(g.pin(N/'release-026-class-allowlist/reviewed-sources.sha256',PREV_JAVA,65536));req(root.is_dir()and not root.is_symlink(),'closed candidate Java root')
    obs={}
    for f in root.rglob('*'):
        req(not f.is_symlink(),'no symlink Java source')
        if f.is_dir():continue
        n=f.relative_to(root).as_posix();b=g.read(f);req(re.fullmatch(r'io/opencore/voxelpreview/[A-Za-z0-9]+\.java',n)and b'\0'not in b,'only exact prior JVM namespace text source');b.decode('utf8');req(re.search(rb'(?m)^package io\.opencore\.voxelpreview;\s*$',b)is not None,'exact JVM package')
        req(re.search(rb'createPackageContext|/data/(?:user|data)/|getExternalFilesDir|getExternalStorage|android\.permission\.|java\.net\.|android\.net\.http|URLConnection|PackageInstaller|ACTION_INSTALL_PACKAGE|REQUEST_INSTALL_PACKAGES|ProcessBuilder|Runtime\.getRuntime\(\)\.exec|setPackage\(|setComponent\(',b)is None,'no explicit migration/network/installer path')
        obs[n]=b
    req(len(prev)==88 and len(obs)==89 and set(obs)==set(prev)|{JAVA_PREFIX+NEW_ROOT+'.java'},'exact prior88 plus finite receipt metrics root')
    req({n for n,h in prev.items()if sha(obs[n])!=h}=={JAVA_PREFIX+x+'.java'for x in CHANGED_ROOTS},'only exact finite Activity/Ticker and two local version sources changed')
    req(sha(obs[JAVA_PREFIX+'FiniteScene3DPreview.java'])==g.BINDER,'unchanged exact finite JNI binder')
    req(b'VERSION="0.27.0"'in obs[JAVA_PREFIX+NEW_ROOT+'.java'],'exact local metric app-version literal')
    return obs

def review(path,h):
    r=p.loads(g.pin(path,h,8192));req(type(r)is dict and set(r)==REVIEW_KEYS and type(r['schema_version'])is int and r['schema_version']==1 and r['package']==PKG and r['version']==VERSION and r['mode']=='next_same_signer_update','exact future independently approved same-Next27 review shape')
    for n in REVIEW_KEYS-{'schema_version','package','version','mode','dex_bytes','dex_class_count','source_commit','source_tree','source_remote_commit','source_remote_tree'}:req(type(r[n])is str and re.fullmatch('[0-9a-f]{64}',r[n]),'exact digest field')
    req(r['source_manifest_sha256']==ORIGINAL and r['native_sha256']==NATIVE and r['native_closure_sha256']==CLOSURE and r['native_modes_sha256']==MODES and r['native_exports_sha256']==EXPORTS,'exact version/native source unchanged pins')
    req(r['previous_apk_sha256']==PREV_APK and r['previous_core_sha256']==PREV_CORE and r['signer_sha256']==PREV_CERT and r['signer_public_key_sha256']==PREV_KEY,'same exact previous Next package/signer/key baseline')
    for n in ('source_commit','source_tree','source_remote_commit','source_remote_tree'):req(type(r[n])is str and re.fullmatch('[0-9a-f]{40}',r[n]),'exact local and independent public Git object IDs')
    req(r['source_tree']==r['source_remote_tree']and r['source_tree']!=PREV_TREE and r['source_commit']!=PREV_LOCAL and r['source_remote_commit']!=PREV_REMOTE,'new reviewed source/identical remote tree')
    req(type(r['dex_bytes'])is int and 112<=r['dex_bytes']<=4*1024*1024 and type(r['dex_class_count'])is int and 749<r['dex_class_count']<=1100,'bounded actual final independent DEX')
    return r

def class_scope(old,new):
    req(len(old)==749 and old<=new,'all previously signed749 retained')
    prefix='Lio/opencore/voxelpreview/'
    for n in new-old:
        req(n.startswith(prefix)and n.endswith(';')and re.fullmatch('[A-Za-z0-9_$]+',n[len(prefix):-1]),'exact previous JVM namespace')
        root=n[len(prefix):-1].split('$',1)[0]
        req(root==NEW_ROOT or root in NESTED_CHANGED and '$'in n,'only finite explicit local metric or changed finite UI nested classes')
        req(re.search(r'Host|Test|Fixture|Fake|Debug|ColdOwner|PhoneProcess|OwnedRouteDiagnostics|PerfWindow',n[len(prefix):-1])is None,'no host/test/other metrics helper')
    req(prefix+NEW_ROOT+';'in new-old,'new local metrics model class')

def dex_proof(raw,prev,r,classlist):
    req(len(raw)==r['dex_bytes']and sha(raw)==r['dex_sha256'],'exact final independent DEX bytes');d=p.dex(raw);req(len(prev['native'])==126 and d['native']==prev['native'],'all126 JNI JVM prototypes unchanged');class_scope(prev['classes'],d['classes'])
    rows=g.pin(classlist,r['dex_classlist_sha256'],131072).decode('ascii').splitlines();req(rows==sorted(set(rows))and len(rows)==r['dex_class_count']and set(rows)==d['classes'],'exact independent full approved class list');return d

def verify_source_review(a,r):
    before=g.pin(H/'previous-026-original-manifest.xml',PREV_ORIGINAL,16384);manifest=g.pin(a.android/'AndroidManifest.xml',r['source_manifest_sha256'],16384);nextxml=next_manifest(before,manifest);java=source_shape(a.android/'src')
    rows=u.java_hashlist(g.pin(a.java_list,r['java_list_sha256'],65536));req(rows=={n:sha(v)for n,v in java.items()},'exact independently approved all89 source bytes')
    g.verify_commit(a.repo,r,manifest,java);g.verify_native_commit(a.repo,r,a.native_stage)
    remote=a.remote_repo.resolve();req(remote!=a.repo.resolve()and remote.is_dir()and not a.remote_repo.is_symlink(),'distinct independent already-fetched public bare Git evidence')
    req(p.git(remote,'rev-parse','--is-bare-repository').decode().strip()=='true'and p.git(remote,'cat-file','-t',r['source_remote_commit']).decode().strip()=='commit'and p.git(remote,'rev-parse',r['source_remote_commit']+'^{tree}').decode().strip()==r['source_tree']and p.git(remote,'cat-file','-t',r['source_tree']).decode().strip()=='tree','exact independent public commit/tree equals reviewed local tree without fetching')
    return java,nextxml

def preflight(a):
    g.ingress();z,cz,d,lib=previous(a);out={'status':'ok','scope':'actual_prior_026_and_unchanged_native_027_prospective_source_only','previous_package':PKG,'previous_version':'0.26.0','next_version':VERSION,'same_signer_expected':True,'same_public_key_expected':True,'native_sha256':NATIVE,'native_source_count':331,'jni_exports':126,'all_previous_artifacts_unchanged':True,'network':False,'physical_install_tested':False,'prospective_review_approved':False}
    if a.android:
        x=next_manifest(g.pin(H/'previous-026-original-manifest.xml',PREV_ORIGINAL,16384),g.read(a.android/'AndroidManifest.xml',16384));java=source_shape(a.android/'src');out.update(candidate_java_count=len(java),candidate_original_manifest_sha256=ORIGINAL,staged_next_manifest_sha256=sha(x))
    return out

def assemble_unsigned(a):
    # Future source route only. Never sign, access keys or create an
    # installable artifact. No invocation in current source-only task.
    req(a.authorize_unsigned_build,'explicit future reviewed unsigned Next27 build authorization required')
    g.ingress();r=review(a.review,a.review_sha);prev,cz,od,lib=previous(a);java,nextxml=verify_source_review(a,r)
    out=a.out.resolve();req(not out.exists()and not out.is_relative_to(a.repo.resolve())and not out.is_relative_to(H),'fresh private unsigned output directory outside source repo')
    def run(*args):subprocess.run([str(x)for x in args],check=True,timeout=300)
    with tempfile.TemporaryDirectory(prefix='next27-unsigned-',dir=out.parent)as private:
        t=Path(private);(t/'classes').mkdir();(t/'dex').mkdir();(t/'AndroidManifest.xml').write_bytes(nextxml)
        files=[]
        for n,b in sorted(java.items()):
            f=t/'src'/n;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(b);files.append(f)
        run(a.javac,'-source','8','-target','8','-classpath',a.jar,'-encoding','UTF-8','-d',t/'classes',*files)
        run(a.tools/'d8','--release','--min-api','29','--lib',a.jar,'--output',t/'dex',*sorted((t/'classes').rglob('*.class')))
        req(list((t/'dex').iterdir())==[t/'dex/classes.dex'],'single DEX output')
        dex=g.read(t/'dex/classes.dex',4*1024*1024);d=dex_proof(dex,od,r,a.classlist)
        run(a.tools/'aapt2','link','-I',a.jar,'--manifest',t/'AndroidManifest.xml','-o',t/'base.zip')
        with zipfile.ZipFile(t/'base.zip','a')as z:
            req(set(z.namelist())=={'AndroidManifest.xml','resources.arsc'},'exact empty base package')
            binary_manifest(prev.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'))
            req(z.read('resources.arsc')==prev.read('resources.arsc')and sha(z.read('resources.arsc'))==RESOURCES,'exact prior resources')
            z.write(t/'dex/classes.dex','classes.dex',compress_type=zipfile.ZIP_DEFLATED)
            f=t/'libvoxelpreview.so';f.write_bytes(lib);z.write(f,p.NATIVE,compress_type=zipfile.ZIP_STORED)
            for n in sorted(p.APK_SET):
                if n.startswith('assets/license/'):
                    f=t/n;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(prev.read(n));z.write(f,n,compress_type=zipfile.ZIP_DEFLATED)
        run(a.tools/'zipalign','-P','16','-f','4',t/'base.zip',t/'aligned.zip')
        raw,z=p.zipcheck(t/'aligned.zip',16*1024*1024);req(set(z.namelist())==p.APK_SET and z.read('classes.dex')==dex and z.read(p.NATIVE)==lib,'one exact reviewed unsigned DEX/native')
        for n in p.APK_SET:
            if n.startswith('assets/license/')or n=='resources.arsc':req(z.read(n)==prev.read(n),'exact prior resources/license bytes')
        acts=binary_manifest(prev.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'));off=p.local_native_align(raw,z)
        req(p.cmd(a.tools/'aapt2','dump','permissions',t/'aligned.zip').decode().strip()=='package: '+PKG,'official same Next zero permissions')
        run(a.tools/'zipalign','-c','-P','16','4',t/'aligned.zip')
        # Read-only verifier must not accept unsigned bytes. Never sign.
        verifier=subprocess.run([str(a.tools/'apksigner'),'verify',str(t/'aligned.zip')],capture_output=True,timeout=30)
        req(verifier.returncode!=0,'unexpected signature verification success for unsigned stage')
        immutable_prior(a)
        out.mkdir(mode=0o700,parents=False);artifact=out/'OpenCoreVoxelPreviewNext-0.27.0-arm64.unsigned.apk'
        with artifact.open('xb')as f:f.write(raw)
        req(sha(g.read(artifact,16*1024*1024))==sha(raw),'exact output bytes after private write')
    return {'status':'ok','scope':'unsigned_same_next_update_not_installable_not_published','package':PKG,'version':VERSION,'previous_version':'0.26.0','artifact_name':artifact.name,'sha256':sha(raw),'bytes':len(raw),'native_data_offset':off,'dex_classes':len(d['classes']),'activities':acts,'permissions':0,'same_signer_expected':True,'same_public_key_expected':True,'source_commit':r['source_commit'],'source_tree':r['source_tree'],'source_remote_commit':r['source_remote_commit'],'source_remote_tree':r['source_remote_tree'],'review_sha256':a.review_sha,'physical_install_tested':False}

def signed(a):
    # Future read-only final audit; does not modify artifact or sign.
    g.ingress();r=review(a.review,a.review_sha);prev,cz,od,lib=previous(a);java,nextxml=verify_source_review(a,r)
    req(a.apk.name=='OpenCoreVoxelPreviewNext-0.27.0-arm64.apk','exact same Next update filename');raw,z=p.zipcheck(a.apk,16*1024*1024);req(sha(raw)==a.apk_sha and a.apk_sha not in {PREV_APK,u.PREV_APK,g.OLDAPK}and set(z.namelist())==p.APK_SET,'exact final new APK hash/entries')
    for n in p.APK_SET:
        if n.startswith('assets/license/')or n=='resources.arsc':req(z.read(n)==prev.read(n),'exact prior resources/licenses')
    acts=binary_manifest(prev.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'));d=dex_proof(z.read('classes.dex'),od,r,a.classlist);req(z.read(p.NATIVE)==lib,'exact unchanged ARM native')
    u.exact_next_signer(p.cmd(a.tools/'apksigner','verify','--verbose','--print-certs',a.apk).decode());p.cmd(a.tools/'zipalign','-c','-P','16','4',a.apk);off=p.local_native_align(raw,z)
    req(p.cmd(a.tools/'aapt2','dump','permissions',a.apk).decode().strip()=='package: '+PKG,'same Next no permissions');req(sha(g.read(a.apk,16*1024*1024))==a.apk_sha,'final APK unchanged');immutable_prior(a)
    return {'status':'ok','scope':'same_next_signed_update_not_original_024_upgrade_not_phone','package':PKG,'version':VERSION,'previous_version':'0.26.0','apk_sha256':a.apk_sha,'signer_sha256':PREV_CERT,'min_api':29,'target_api':35,'permissions':0,'activities':acts,'exported_activities':1,'java_classes':len(d['classes']),'jni_exports':126,'native_sha256':NATIVE,'native_data_offset':off,'native_source_count':331,'all_native_source_modes_verified':True,'old_fallback_unchanged':True,'previous_next_unchanged':True,'same_next_signer':True,'previous_apk_sha256':PREV_APK,'previous_core_sha256':PREV_CORE,'data_migration':False,'network':False,'physical_install_tested':False,**g.review_binding(r,a.review_sha,z.read('AndroidManifest.xml'),PREV_KEY),'source_remote_commit':r['source_remote_commit'],'source_remote_tree':r['source_remote_tree']}

def arguments(q,final=False,assembly=False):
    for n in ('old24-apk','old24-core','prev25-apk','prev25-core','prev26-apk','prev26-core','tools','native','native-rebuild-b','native-stage'):q.add_argument('--'+n,type=Path,required=True)
    q.add_argument('--android',type=Path,required=final)
    if final:
        for n in ('repo','remote-repo','review','java-list','classlist'):q.add_argument('--'+n,type=Path,required=True)
        q.add_argument('--review-sha',required=True)
        if assembly:
            for n in ('jar','javac','out'):q.add_argument('--'+n,type=Path,required=True)
            q.add_argument('--authorize-unsigned-build',action='store_true')
        else:
            q.add_argument('--apk',type=Path,required=True);q.add_argument('--apk-sha',required=True)

def main():
    ap=argparse.ArgumentParser(description=__doc__);sub=ap.add_subparsers(dest='command',required=True);arguments(sub.add_parser('preflight'));arguments(sub.add_parser('assemble-unsigned'),True,True);arguments(sub.add_parser('signed'),True);a=ap.parse_args()
    try:print(json.dumps({'preflight':preflight,'assemble-unsigned':assemble_unsigned,'signed':signed}[a.command](a),indent=2,sort_keys=True))
    except(ValueError,KeyError,TypeError,OSError,UnicodeError,struct.error,ET.ParseError,zipfile.BadZipFile,subprocess.SubprocessError,StopIteration)as e:print('future Next27 gate rejected: '+type(e).__name__+': '+str(e),file=sys.stderr);return 2
    return 0
if __name__=='__main__':raise SystemExit(main())
