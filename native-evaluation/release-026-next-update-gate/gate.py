#!/usr/bin/env python3
"""Isolated source-only normal update gate for existing .25 Next test app.
Not original .24 package. No key generation, signing, install, migration,
endpoint, network or publication. Final reviewed .26 record deliberately absent.
"""
import argparse,copy,hashlib,importlib.util,json,os,re,stat,struct,subprocess,sys,tempfile,xml.etree.ElementTree as ET,zipfile
from pathlib import Path
HERE=Path(__file__).resolve().parent;N=HERE.parent
G=N/'release-025-next-package/gate.py'
if hashlib.sha256(G.read_bytes()).hexdigest()!='355e0f7be43b2449d6ef0dcf3707f559b34a2d698c7c50d64a2e81818a7ca0d8':raise RuntimeError('pinned prior exact Next gate differs')
sp=importlib.util.spec_from_file_location('next025_gate',G);g=importlib.util.module_from_spec(sp);sp.loader.exec_module(g)
p=g.p;req,sha=g.req,g.sha;A=g.A;X=g.X;PKG=g.NEXT;LABEL=g.LABEL
PREV_APK='8adf7c93378814772dbab601eb2548287f2ae6eb3ccba0f8a66355f69d0ab341';PREV_CORE='6ff671a84234a031c35ff4f8f2937b52b98cc6cbf7213636277c3d809833d6d9'
PREV_CERT='76d9f28219d48c2fb774df4626fcba9113947253f15f29bb505d951d49ad36cf';PREV_PUBLIC_KEY='c83f3423fe08536251276eb4d8b4bf039abf3187bcff5b6224541a0bb2db4dfc'
PREV_ORIGINAL_MANIFEST='9934ea07bcecb91ea5c7fc206cae3420dd2f243563079e95f75dcd1c53271701'
PREV_NEXT_MANIFEST='a835c4eaef4bd1d7594328007708ae68296f085b2d1047ec06b020faf5a41a72';PREV_AXML='40fc72a85337cd5de18523649427a2828d5161dbea69f783dc49e46da29b1e4d'
NEXT_AXML='339c766670c4ac59a48074db9a32bc8793ad973777f63edccaec8f78dbf45531';RESOURCES='1fa3cb291285348ec1b33c85e7317d989467707f4791c4e5302f2d312d1e18c8'
PREV_JAVA='2d09a9f81e8bee731d1be4f7478875ff62a5471d1ae2315853dbe4ca2c716308';PREV_DCLASS='530e6ee9d394402809edf8c6ff760e7b8deb83d40bd359dd1aca59a2142e222e';PREV_DEX='27d151747072563d92b7bc2d7375af06ae7aa3ab02b4c343731bb9f346178d07'
PREV_REVIEW='b2e1cddd7fd57fe3334bbe03f50bb1271b853f5df723ba0ff834faf478b6bdbf';PREV_LOCAL='143ae3d58470a6c41143692922e66a8eb3c7c78c';PREV_REMOTE='3eab13ec44eb31b991b7e64b167fbb340d60085b';PREV_TREE='ef2da9ca2f171fca11cf5cfc2869f436e0c7c4af'
NATIVE=g.NATIVE;CLOSURE=g.CLOSURE;MODES=g.MODES;EXPORTS=g.EXPORTS
# Provisional reviewed stage scope; exact final reviewed pins mandatory.
CANDIDATE_MANIFEST='4511f80cb83d542029d9b86e18423dac51be11ea1519822bb52e849a04c3101a'
JAVA_PREFIX='io/opencore/voxelpreview/'
NEW_ROOT='FiniteScene3DInteractiveTicker'
CHANGED_ROOTS={'FiniteScene3DManualActivity','FiniteScene3DManualSession','ManualFeedback','FeedbackPanel'}
NESTED_CHANGED={'FiniteScene3DManualActivity','FiniteScene3DManualSession'}

def exact_next_signer(text):
    # The prior .25 test cert and public-key pair are fixed. g.signer_values
    # also checks v3 and exactly one signer, rejects original .24 cert/key.
    g.signer_values(text,PREV_CERT,PREV_PUBLIC_KEY)
    req(re.findall(r'^Number of signers: (.*)$',text,re.M)==['1'] and re.findall(r'^Verified using v3 scheme \(APK Signature Scheme v3\): (.*)$',text,re.M)==['true'],'unambiguous exact v3 result and one signer')

def previous(a):
    # Original fallback is still independently verified and unchanged.
    old24,old24core,od24,oe24=g.old_archive(a.old24_apk,a.old24_core,a.tools)
    raw,z=p.zipcheck(a.prev_apk,16*1024*1024,2261607);req(sha(raw)==PREV_APK and set(z.namelist())==p.APK_SET,'exact previous signed .25 Next APK')
    cr,cz=p.zipcheck(a.prev_core,32*1024*1024,1965437);req(sha(cr)==PREV_CORE,'exact previous .25 Next Core')
    d=p.dex(z.read('classes.dex'));e=p.elf(z.read(p.NATIVE))
    req(sha(z.read('classes.dex'))==PREV_DEX and len(z.read('classes.dex'))==798804 and len(d['classes'])==724 and len(d['native'])==126,'prior exact .25 DEX')
    req(d['native']==dict(od24['native'],**g.NEW_NATIVE) and set(d['native'])==e['exports'],'prior exact 126 prototypes and exports')
    req(sha(z.read(p.NATIVE))==NATIVE and z.read(p.NATIVE)==cz.read(p.NATIVE) and len(z.read(p.NATIVE))==g.NATIVE_SIZE and e['needed']==p.NEEDED and e['loads']==4,'prior exact .25 native')
    req(len(z.read('resources.arsc'))==40 and sha(z.read('resources.arsc'))==RESOURCES,'exact prior resources')
    req(sha(z.read('AndroidManifest.xml'))==PREV_AXML and g.binary_manifest(old24.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'))==9,'exact previous .next manifest')
    for n in p.APK_SET:
        if n.startswith('assets/license/'):req(z.read(n)==old24.read(n),'unchanged prior licenses')
    files={n for n in cz.namelist()if n.startswith('source/')}
    req(len(files)==331 and set(cz.namelist())==files|p.CORE_META and len(cz.namelist())==339,'exact previous Core closure')
    req(sha(cz.read(p.TYPED))==p.OLD_TYPED and cz.read(p.TYPED)==old24core.read(p.TYPED) and len(p.elf(cz.read(p.TYPED))['exports'])==24,'prior exact typed ABI24')
    cm=p.loads(cz.read('manifest.json'))
    want={'version':'0.25.0','application_id':PKG,'apk_sha256':PREV_APK,'source_commit':PREV_LOCAL,'source_remote_commit':PREV_REMOTE,'source_tree':PREV_TREE,'source_remote_tree':PREV_TREE,'signer_sha256':PREV_CERT,'signer_public_key_sha256':PREV_PUBLIC_KEY,'review_sha256':PREV_REVIEW,'reviewed_dex_sha256':PREV_DEX,'native_rebuild_sha256':NATIVE,'native_source_count':331,'previous_core_sha256':g.OLDCORE}
    req(all(cm.get(k)==v for k,v in want.items())and cm.get('data_migration')is False and cm.get('upgrade_0_24')is False,'exact previous Core review-bound identity')
    exact_next_signer(p.cmd(a.tools/'apksigner','verify','--verbose','--print-certs',a.prev_apk).decode())
    p.cmd(a.tools/'zipalign','-c','-P','16','4',a.prev_apk);p.local_native_align(raw,z)
    req(p.cmd(a.tools/'aapt2','dump','permissions',a.prev_apk).decode().strip()=='package: '+PKG,'official prior .next zero perms')
    req(sha(g.read(a.prev_apk,16*1024*1024))==PREV_APK and sha(g.read(a.old24_apk,16*1024*1024))==g.OLDAPK,'previous APK bytes unchanged')
    return z,cz,d,e,old24core

def version_bytes(previous,old,new):
    a=('android:versionCode="'+old[0]+'"').encode();b=('android:versionName="'+old[1]+'"').encode()
    req(previous.count(a)==previous.count(b)==1,'exact prior source version tokens')
    return previous.replace(a,('android:versionCode="'+new[0]+'"').encode()).replace(b,('android:versionName="'+new[1]+'"').encode())

def original_manifest(previous25,candidate26):
    req(sha(previous25)==PREV_ORIGINAL_MANIFEST,'exact previous .25 original-ID source manifest')
    req(candidate26==version_bytes(previous25,('25','0.25.0'),('26','0.26.0')) and sha(candidate26)==CANDIDATE_MANIFEST,'original-ID candidate exact version-only bytes')
    r=g.xml(candidate26);req(r.get('package')==g.OLD and len(r.find('application'))==9,'original source nine activities')
    return r

def next_manifest(previous25,candidate26):
    original_manifest(previous25,candidate26)
    # Existing .25 transform pinned to actual reviewed source; only version
    # tokens change, label/appId/all original-class fully qualified unchanged.
    old24=g.pin(N/'release-025-next-package/old-024-manifest.xml',g.OLDMAN,16384)
    before=g.next_manifest(old24,previous25);req(sha(before)==PREV_NEXT_MANIFEST,'exact previous .next source')
    after=version_bytes(before,('25','0.25.0'),('26','0.26.0'))
    r=g.xml(after);req(r.get('package')==PKG and r.get(X+'versionCode')=='26'and r.get(X+'versionName')=='0.26.0','same package monotonic version')
    return after

def binary_manifest(previous25,candidate26):
    req(sha(previous25)==PREV_AXML,'exact actual prior signed AXML')
    want=copy.deepcopy(p.axml(previous25))
    req(want[1][(None,'package')]==PKG and type(want[1][(A,'versionCode')])is int and want[1][(A,'versionCode')]==25,'prior package/version')
    want[1][(A,'versionCode')]=26;want[1][(A,'versionName')]='0.26.0'
    req(g.exact(want,p.axml(candidate26)) and sha(candidate26)==NEXT_AXML,'exact compiled binary manifest and full typed version-only comparison')
    return 9

def native_unchanged(a,cz,old24core,d,e):
    syms=g.closure(a.native_stage,old24core)
    lib=g.pin(a.native,NATIVE,4*1024*1024)
    x=p.elf(lib);req(len(lib)==g.NATIVE_SIZE and x==e and set(d['native'])==syms==x['exports'] and len(syms)==126,'exact unchanged native/126, same prior ELF')
    g.dual_rebuild(a.native,a.native_rebuild_b);req(lib==cz.read(p.NATIVE),'same exact prior signed native A/B/Core')
    rows=(a.native_stage/'source-closure.sha256').read_text().splitlines();paths={n for h,n in (row.split('  ',1)for row in rows)}
    req(paths=={n[7:]for n in cz.namelist()if n.startswith('source/')},'exact same331 prior native paths')
    for n in paths:
        f=a.native_stage/n
        req(f.read_bytes()==cz.read('source/'+n)and stat.S_IMODE(f.stat().st_mode)==stat.S_IMODE(cz.getinfo('source/'+n).external_attr>>16),'exact prior native source bytes/modes unchanged')
    return lib

def review(path,h):
    r=p.loads(g.pin(path,h,8192))
    keys={'schema_version','package','version','mode','source_manifest_sha256','java_list_sha256','dex_sha256','dex_bytes','dex_classlist_sha256','dex_class_count','native_sha256','native_closure_sha256','native_modes_sha256','native_exports_sha256','source_commit','source_tree','previous_apk_sha256','previous_core_sha256','signer_sha256','signer_public_key_sha256'}
    req(type(r)is dict and set(r)==keys and type(r['schema_version'])is int and r['schema_version']==1 and r['package']==PKG and r['version']=='0.26.0'and r['mode']=='next_same_signer_update','exact reviewed same-package .26 update record')
    for n in ('source_manifest_sha256','java_list_sha256','dex_sha256','dex_classlist_sha256','native_sha256','native_closure_sha256','native_modes_sha256','native_exports_sha256','previous_apk_sha256','previous_core_sha256','signer_sha256','signer_public_key_sha256'):
        req(type(r[n])is str and re.fullmatch('[0-9a-f]{64}',r[n]),'reviewed exact digest field')
    req(r['source_manifest_sha256']==CANDIDATE_MANIFEST and r['native_sha256']==NATIVE and r['native_closure_sha256']==CLOSURE and r['native_modes_sha256']==MODES and r['native_exports_sha256']==EXPORTS,'exact manifest/native unchanged pins')
    req(r['previous_apk_sha256']==PREV_APK and r['previous_core_sha256']==PREV_CORE and r['signer_sha256']==PREV_CERT and r['signer_public_key_sha256']==PREV_PUBLIC_KEY,'same exact previous Next family and signer pair')
    req(all(type(r[n])is str and re.fullmatch('[0-9a-f]{40}',r[n])for n in ('source_commit','source_tree')),'exact source commit/tree')
    req(type(r['dex_bytes'])is int and 112<=r['dex_bytes']<=4*1024*1024 and type(r['dex_class_count'])is int and 724<r['dex_class_count']<=1100,'bounded final reviewed DEX')
    return r

def java_hashlist(raw):
    d={}
    for line in raw.decode('ascii').splitlines():
        q=re.fullmatch(r'([0-9a-f]{64})  (io/opencore/voxelpreview/[A-Za-z0-9]+\.java)',line)
        req(q is not None and q[2]not in d,'exact reviewed Java hash list');d[q[2]]=q[1]
    req(list(d)==sorted(d),'sorted Java paths');return d

def source_shape(root):
    """Preflight boundary only, no auto approval/list generation."""
    prev=java_hashlist(g.pin(N/'release-025-class-allowlist/reviewed-sources.sha256',PREV_JAVA,65536))
    req(root.is_dir()and not root.is_symlink(),'closed Java root')
    observed={}
    for f in root.rglob('*'):
        req(not f.is_symlink(),'no Java symlink')
        if f.is_dir():continue
        path=f.relative_to(root).as_posix();b=g.read(f);req(re.fullmatch(r'io/opencore/voxelpreview/[A-Za-z0-9]+\.java',path)and b'\0'not in b,'only prior Java namespace text')
        b.decode('utf8');req(re.search(rb'(?m)^package io\.opencore\.voxelpreview;\s*$',b)is not None,'exact old JVM package')
        req(re.search(rb'createPackageContext|/data/(?:user|data)/|getExternalFilesDir|getExternalStorage|android\.permission\.|java\.net\.|android\.net\.http|URLConnection|PackageInstaller|ACTION_INSTALL_PACKAGE|REQUEST_INSTALL_PACKAGES|ProcessBuilder|Runtime\.getRuntime\(\)\.exec|setPackage\(|setComponent\(',b)is None,'no explicit migration/network/installer path')
        observed[path]=b
    hashes={n:sha(b)for n,b in observed.items()}
    req(len(prev)==87 and len(observed)==88 and set(observed)==set(prev)|{JAVA_PREFIX+NEW_ROOT+'.java'},'exact prior87 + one finite interactive ticker')
    changed={n for n,h in prev.items()if hashes[n]!=h}
    req(changed=={JAVA_PREFIX+x+'.java'for x in CHANGED_ROOTS},'only four reviewed finite UI/session and local version sources changed')
    req(sha(observed[JAVA_PREFIX+'FiniteScene3DPreview.java'])==g.BINDER,'unchanged exact finite JNI binder')
    return observed

def sources(root,reviewed,listing):
    java=source_shape(root);want=java_hashlist(g.pin(listing,reviewed['java_list_sha256'],65536))
    req(want=={n:sha(b)for n,b in java.items()},'exact final independently reviewed complete88 Java bytes')
    return java

def class_scope(old_classes,new_classes):
    req(len(old_classes)==724 and old_classes<=new_classes,'all prior724 classes retained')
    q='Lio/opencore/voxelpreview/'
    for n in new_classes-old_classes:
        req(n.startswith(q)and n.endswith(';')and re.fullmatch('[A-Za-z0-9_$]+',n[len(q):-1]),'no appId/JVM namespace drift')
        root=n[len(q):-1].split('$',1)[0]
        req(root==NEW_ROOT or root in NESTED_CHANGED and '$'in n,'only new ticker/finite UI nested synthetic scopes')
        req(re.search(r'Host|Test|Fixture|Fake|Debug|ColdOwner|PhoneProcess|PerfWindow|OwnedRouteDiagnostics',root)is None,'no helper/metrics route')
    req(q+NEW_ROOT+';'in new_classes-old_classes,'actual new ticker class')
def dex_proof(raw,prev,reviewed,classlist):
    req(len(raw)==reviewed['dex_bytes']and sha(raw)==reviewed['dex_sha256'],'exact independently compiled final DEX')
    d=p.dex(raw);req(len(prev['native'])==126 and d['native']==prev['native'],'all prior126 JVM prototypes unchanged')
    class_scope(prev['classes'],d['classes'])
    rows=g.pin(classlist,reviewed['dex_classlist_sha256'],131072).decode('ascii').splitlines()
    req(rows==sorted(set(rows))and len(rows)==reviewed['dex_class_count']and set(rows)==d['classes'],'exact full independent classlist')
    return d

def verify_reviewed(a):
    g.ingress();r=review(a.review,a.review_sha);z,cz,d,e,old24core=previous(a)
    previous_manifest=g.pin(HERE/'previous-025-original-manifest.xml',PREV_ORIGINAL_MANIFEST,16384)
    manifest=g.pin(a.android/'AndroidManifest.xml',r['source_manifest_sha256'],16384);nextxml=next_manifest(previous_manifest,manifest)
    java=sources(a.android/'src',r,a.java_list);g.verify_commit(a.repo,r,manifest,java)
    lib=native_unchanged(a,cz,old24core,d,e);g.verify_native_commit(a.repo,r,a.native_stage)
    return r,z,cz,d,java,nextxml,lib

def preflight(a):
    """No approval record, no build or artifact creation."""
    g.ingress();z,cz,d,e,old24core=previous(a)
    b=native_unchanged(a,cz,old24core,d,e)
    out={'status':'ok','scope':'actual_prior_025_and_unchanged_native_preflight_no_026_review_or_apk','previous_package':PKG,'previous_version':'0.25.0','next_version':'0.26.0','same_signer_expected':True,'same_public_key_expected':True,'native_sha256':sha(b),'native_source_count':331,'jni_exports':126,'old24_fallback_unchanged':True,'network':False,'physical_install_tested':False}
    if a.android:
        manifest=g.read(a.android/'AndroidManifest.xml',16384);nextxml=next_manifest(g.pin(HERE/'previous-025-original-manifest.xml',PREV_ORIGINAL_MANIFEST,16384),manifest)
        java=source_shape(a.android/'src');out.update(candidate_source_manifest_sha256=sha(manifest),staged_next_manifest_sha256=sha(nextxml),candidate_java_count=len(java),candidate_sources_approved=False)
    return out

def stage(a):
    r,z,cz,d,java,nextxml,lib=verify_reviewed(a)
    out=a.out.resolve();req(not out.exists()and not out.is_relative_to(a.repo.resolve())and not out.is_relative_to(HERE),'fresh private scratch')
    out.mkdir(mode=0o700,parents=False);(out/'AndroidManifest.xml').write_bytes(nextxml)
    for n,b in java.items():
        f=out/'src'/n;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(b)
    return {'status':'ok','scope':'same_next_update_source_stage_only_no_build_or_sign','package':PKG,'version':'0.26.0','source_commit':r['source_commit'],'source_tree':r['source_tree'],'manifest_sha256':sha(nextxml),'java_count':len(java),'native_unchanged':True,'physical_install_tested':False}

def assemble_unsigned(a):
    # Inactive unless parent explicitly authorizes *after* review and commit.
    # This function never signs, creates/opens keys, or installs an APK.
    req(a.authorize_unsigned_build,'explicit future unsigned same-Next build switch required')
    r,prev,cz,od,java,nextxml,lib=verify_reviewed(a)
    out=a.out.resolve();req(not out.exists()and not out.is_relative_to(a.repo.resolve())and not out.is_relative_to(HERE),'fresh private unsigned output directory outside repo')
    def run(*args):subprocess.run([str(x)for x in args],check=True,timeout=300)
    with tempfile.TemporaryDirectory(prefix='next-update-unsigned-',dir=out.parent)as private:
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
            req(z.read('resources.arsc')==prev.read('resources.arsc') and sha(z.read('resources.arsc'))==RESOURCES,'exact same Next resources')
            z.write(t/'dex/classes.dex','classes.dex',compress_type=zipfile.ZIP_DEFLATED)
            f=t/'libvoxelpreview.so';f.write_bytes(lib);z.write(f,p.NATIVE,compress_type=zipfile.ZIP_STORED)
            for n in sorted(p.APK_SET):
                if n.startswith('assets/license/'):
                    f=t/n;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(prev.read(n));z.write(f,n,compress_type=zipfile.ZIP_DEFLATED)
        run(a.tools/'zipalign','-P','16','-f','4',t/'base.zip',t/'aligned.zip')
        raw,z=p.zipcheck(t/'aligned.zip',16*1024*1024)
        req(set(z.namelist())==p.APK_SET and z.read('classes.dex')==dex and z.read(p.NATIVE)==lib,'one unsigned reviewed DEX/native')
        for n in p.APK_SET:
            if n.startswith('assets/license/')or n=='resources.arsc':req(z.read(n)==prev.read(n),'exact previous license/resource bytes')
        acts=binary_manifest(prev.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'));off=p.local_native_align(raw,z)
        req(p.cmd(a.tools/'aapt2','dump','permissions',t/'aligned.zip').decode().strip()=='package: '+PKG,'official zero permissions')
        run(a.tools/'zipalign','-c','-P','16','4',t/'aligned.zip')
        # Read-only verifier must reject unsigned output; never call sign.
        v=subprocess.run([str(a.tools/'apksigner'),'verify',str(t/'aligned.zip')],capture_output=True,timeout=30)
        req(v.returncode!=0,'unexpected signed verification result')
        req(sha(g.read(a.prev_apk,16*1024*1024))==PREV_APK and sha(g.read(a.old24_apk,16*1024*1024))==g.OLDAPK,'both prior APKs still exact before publication to private scratch')
        out.mkdir(mode=0o700,parents=False)
        artifact=out/'OpenCoreVoxelPreviewNext-0.26.0-arm64.unsigned.apk';artifact.write_bytes(raw)
    return {'status':'ok','scope':'unsigned_same_next_update_not_installable_not_published','package':PKG,'version':'0.26.0','previous_version':'0.25.0','artifact_name':artifact.name,'sha256':sha(raw),'bytes':len(raw),'native_data_offset':off,'dex_classes':len(d['classes']),'activities':acts,'permissions':0,'same_signer_expected':True,'same_public_key_expected':True,'physical_install_tested':False}

def signed(a):
    r,prev,cz,od,java,nextxml,lib=verify_reviewed(a)
    req(a.apk.name=='OpenCoreVoxelPreviewNext-0.26.0-arm64.apk','explicit .next update filename')
    raw,z=p.zipcheck(a.apk,16*1024*1024);req(sha(raw)==a.apk_sha and set(z.namelist())==set(prev.namelist())==p.APK_SET,'exact final APK pin/entries')
    for n in p.APK_SET:
        if n.startswith('assets/license/')or n=='resources.arsc':req(z.read(n)==prev.read(n),'all prior license/resource bytes exact')
    acts=binary_manifest(prev.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'))
    d=dex_proof(z.read('classes.dex'),od,r,a.classlist);req(z.read(p.NATIVE)==lib,'unchanged exact prior native')
    exact_next_signer(p.cmd(a.tools/'apksigner','verify','--verbose','--print-certs',a.apk).decode())
    p.cmd(a.tools/'zipalign','-c','-P','16','4',a.apk);off=p.local_native_align(raw,z)
    req(p.cmd(a.tools/'aapt2','dump','permissions',a.apk).decode().strip()=='package: '+PKG,'same .next no permissions')
    req(sha(g.read(a.apk,16*1024*1024))==a.apk_sha and sha(g.read(a.prev_apk,16*1024*1024))==PREV_APK and sha(g.read(a.old24_apk,16*1024*1024))==g.OLDAPK,'final/prior/fallback immutable artifact recheck')
    return {'status':'ok','scope':'same_next_signed_update_not_original_024_upgrade_not_phone','package':PKG,'version':'0.26.0','previous_version':'0.25.0','apk_sha256':a.apk_sha,'signer_sha256':PREV_CERT,
            'min_api':29,'target_api':35,'permissions':0,'activities':acts,'exported_activities':1,'java_classes':len(d['classes']),'jni_exports':126,'native_sha256':NATIVE,'native_data_offset':off,'native_source_count':331,'all_native_source_modes_verified':True,
            'old_fallback_unchanged':True,'previous_next_unchanged':True,'data_migration':False,'network':False,'physical_install_tested':False,'same_next_signer':True,'previous_apk_sha256':PREV_APK,'previous_core_sha256':PREV_CORE,
            **g.review_binding(r,a.review_sha,z.read('AndroidManifest.xml'),PREV_PUBLIC_KEY)}

def main():
    ap=argparse.ArgumentParser(description=__doc__);sub=ap.add_subparsers(dest='command',required=True)
    for mode in ('preflight','stage','assemble-unsigned','signed'):
        q=sub.add_parser(mode)
        for n in ('old24-apk','old24-core','prev-apk','prev-core','tools','native','native-rebuild-b','native-stage'):q.add_argument('--'+n,type=Path,required=True)
        q.add_argument('--android',type=Path,required=mode!='preflight')
        if mode!='preflight':
            for n in ('repo','review','java-list'):q.add_argument('--'+n,type=Path,required=True)
            q.add_argument('--review-sha',required=True)
        if mode in ('stage','assemble-unsigned'):q.add_argument('--out',type=Path,required=True)
        if mode=='assemble-unsigned':
            for n in ('jar','javac','classlist'):q.add_argument('--'+n,type=Path,required=True)
            q.add_argument('--authorize-unsigned-build',action='store_true')
        if mode=='signed':
            q.add_argument('--apk',type=Path,required=True);q.add_argument('--apk-sha',required=True);q.add_argument('--classlist',type=Path,required=True)
    a=ap.parse_args()
    try:print(json.dumps({'preflight':preflight,'stage':stage,'assemble-unsigned':assemble_unsigned,'signed':signed}[a.command](a),indent=2,sort_keys=True))
    except (ValueError,KeyError,TypeError,OSError,UnicodeError,struct.error,ET.ParseError,zipfile.BadZipFile,subprocess.SubprocessError,StopIteration)as e:print('next update gate rejected: '+type(e).__name__+': '+str(e),file=sys.stderr);return 2
    return 0
if __name__=='__main__':raise SystemExit(main())
