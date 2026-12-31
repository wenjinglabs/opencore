#!/usr/bin/env python3
"""Source-only future .27 same-Next Core companion gate. Never signs or installs.
Actual package route needs separate explicit authorization and exact actual
signed APK/review/audit/public source tree; no new content or network.
"""
import argparse,hashlib,importlib.util,json,os,stat,struct,subprocess,sys,tempfile,zipfile
from pathlib import Path
H=Path(__file__).resolve().parent;N=H.parent

def module(path,digest,name):
    if hashlib.sha256(path.read_bytes()).hexdigest()!=digest:raise RuntimeError('pinned source dependency differs: '+path.name)
    sp=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(sp);sp.loader.exec_module(m);return m
c=module(N/'release-026-next-core/assemble.py','b0ccf8822bc35f53022e904a8eb044d8bba15c718ad2fe4c8046c0c22b8e8663','prior026_core')
v=module(N/'release-027-next-update-gate/gate.py','f5b2eebb3834664e774e974a59c64988bdb5cf50081dece981cf29f81eb9d410','next027_gate')
b=c.b;p=v.p;req=b.require;sha=b.sha
LOCAL='7d948d2b87e2acb0674f0a74fbac2b4491218592';REMOTE='6dd422baa12f2c3c0e0f49fa35acb5c51f797827';TREE='41f15ff5b7f3c59d63755bdcff6229b7eaa880c6'
JAVA='06073321095e899744b15cb12ef545ff8580bd5f17581dea290081c2d3ff6457';DEX='27ad3a5adef68a2552f58675fd9cc8701de95270dc9d3bc9af973c39058a72f8';CLASS='51a171dabfabe50d1114a9d6ca7093c6e6b5275899c18ec57fad9f6fbdfdf10a'
# Closed independent review record must be provided/pinned after approval.
# A prospective source check alone cannot open final packaging route.
REVIEW='5b434439beac2a732feef830bf5b51b81197b7276babca4431f977088e690487'
NAME='OpenCoreNativeCoreNext-0.27.0-arm64.zip';VERSION='0.27.0';AUDIT_KEYS=c.AUDIT_KEYS|{'source_remote_commit','source_remote_tree'}
README=("OpenCore Native Core Next 0.27.0; companion to the same-package same-signer io.opencore.voxelpreview.next test-app update from 0.26; not an upgrade of original 0.24.\n"
        "Android ARM64 API29+. One original Rust engine preview JNI and separate reusable typed-control ABI; native source and library bytes unchanged from 0.26 Next.\n"
        "Exact pinned native sources and licenses; no worlds, keys or private data in this allowlisted archive.\n"
        "No data migration, automatic update, network reporting, physical device install, FPS, memory, power or Minecraft Java/modpack compatibility claim. See manifest.json.\n").encode()

def exact_product_fields(r):
    req(r['source_commit']==LOCAL and r['source_tree']==TREE and r['source_remote_commit']==REMOTE and r['source_remote_tree']==TREE and r['java_list_sha256']==JAVA and r['dex_sha256']==DEX and r['dex_bytes']==828628 and r['dex_classlist_sha256']==CLASS and r['dex_class_count']==756,'exact final independently reviewed product source/DEX')

def exact_review(a):
    req(type(REVIEW)is str and a.review_sha==REVIEW,'closed independent actual .27 review pin required before final route')
    r=v.review(a.review,a.review_sha);exact_product_fields(r);return r

def prior_data(a):
    # The previous actual signed gate independently checks .24/.25/.26 APKs,
    # all exact source/native A+B and typed/license bytes across prior Core.
    prev,cz,d,native=v.previous(a);context=b.pins();leaves=b.load_stage(a.native_stage,context)
    req(b.link_bytes(a.native,a.native_rebuild_b)==native,'exact unchanged independent canonical A/B native')
    raw=b.pin(a.prev26_core,v.PREV_CORE,b.CAP_CORE);z=b.zip_open(raw,b.CORE_META|{'source/'+n for n in leaves},b.CAP_CORE)
    expect={'README.txt':0o644,'manifest.json':0o644,b.NP:0o644,b.TP:0o644,b.HP:0o644,**{'licenses/'+n:0o644 for n in b.LICENSES},**{'source/'+n:context[2][n]for n in leaves}}
    req(len(expect)==339 and set(expect)==set(z.namelist()),'exact unchanged prior Core member set')
    data={}
    for i in z.infolist():
        n=i.filename;mode=expect[n];val=z.read(i)
        req(i.date_time==b.TIME and i.create_system==3 and i.external_attr>>16==(stat.S_IFREG|mode)and i.extra==b''and i.comment==b''and i.compress_type==zipfile.ZIP_DEFLATED,'exact prior canonical member metadata')
        if n.startswith('source/'):req(val==leaves[n[7:]],'exact all prior native source/mode bytes')
        data[n]=(val,mode)
    req(not z.comment and z.read(b.NP)==native and sha(z.read(b.TP))==b.TYPED and len(p.elf(z.read(b.TP))['exports'])==24 and sha(z.read(b.HP))==b.HEADER and z.read(b.HP)==leaves[b.PREFIX+'typed-core-api/typed_core.h'],'exact prior native/typed ABI24/header')
    for n,h in b.LICENSES.items():req(sha(z.read('licenses/'+n))==h and prev.read('assets/license/'+n)==z.read('licenses/'+n),'same prior Rust licenses')
    req(prev.read('assets/license/LICENSE-OpenCore-Apache-2.0')==leaves[b.PROJECT_LICENSE],'same project license')
    old=p.loads(z.read('manifest.json'))
    req(old['typed_dependency_count']==sum(b.typed_dep(n)for n in leaves)==25,'exact typed dependencies25')
    req(old['schema_version']==3 and old['state']=='review_bound_same_next_update' and old['version']=='0.26.0'and old['application_id']==v.PKG and old['source_tree']==v.PREV_TREE and old['source_remote_commit']==v.PREV_REMOTE and old['signer_sha256']==v.PREV_CERT and old['signer_public_key_sha256']==v.PREV_KEY and old['same_next_signer']is True and old['native_unchanged']is True,'exact definitive previous .26 Core metadata')
    v.immutable_prior(a)
    return old,data

def prospective_source(a):
    # Actual already-composed local source proof, no claim of a closed
    # reviewer record or public fetch here. Exact independently produced
    # source list pin and known source/tree established by parent/reviewer.
    before=v.g.pin(v.H/'previous-026-original-manifest.xml',v.PREV_ORIGINAL,16384);manifest=v.g.pin(a.android/'AndroidManifest.xml',v.ORIGINAL,16384);v.next_manifest(before,manifest);java=v.source_shape(a.android/'src')
    jl=v.u.java_hashlist(v.g.pin(a.java_list,JAVA,65536));req(jl=={n:sha(x)for n,x in java.items()},'exact independently reviewed89 complete source bytes')
    r={'source_commit':LOCAL,'source_tree':TREE};v.g.verify_commit(a.repo,r,manifest,java);v.g.verify_native_commit(a.repo,r,a.native_stage)
    return len(java)

def preflight(a,closed=False):
    old,data=prior_data(a);count=prospective_source(a);r=None
    if closed:
        r=exact_review(a);v.verify_source_review(a,r)
    return r,old,data,count

def preflight_result(a):
    r,old,data,count=preflight(a,a.review is not None)
    return {'status':'ok','scope':'actual_prior_026_and_reviewed_027_source_preflight_no_apk_or_core_build','previous_apk_sha256':v.PREV_APK,'previous_core_sha256':v.PREV_CORE,'source_count':331,'source_executable_count':44,'typed_dependency_count':25,'entries':len(data),'native_sha256':v.NATIVE,'native_unchanged':True,'jni_exports':126,'source_commit':LOCAL,'source_tree':TREE,'java_source_count':count,'independent_review_record_verified':r is not None,'source_remote_commit':REMOTE if r else None,'source_remote_tree':TREE if r else None,'review_sha256':REVIEW if r else None,'reviewed_dex_classes':756,'same_next_signer_expected':True,'physical_install_tested':False,'new_apk_verified':False,'new_core_built':False,'network':False}

def audit_shape(raw,r,apk_sha,audit_sha,review_sha):
    req(b.fullhash(apk_sha)and b.fullhash(audit_sha)and b.fullhash(review_sha) and apk_sha not in {v.PREV_APK,v.u.PREV_APK,v.g.OLDAPK},'distinct exact new signed artifact hash');req(sha(raw)==audit_sha,'exact audit pin')
    d=b.loads(raw);req(type(d)is dict and set(d)==AUDIT_KEYS,'exact final .27 signed audit shape')
    want={'status':'ok','scope':'same_next_signed_update_not_original_024_upgrade_not_phone','package':v.PKG,'version':VERSION,'previous_version':'0.26.0','apk_sha256':apk_sha,'signer_sha256':v.PREV_CERT,'signer_public_key_sha256':v.PREV_KEY,'min_api':29,'target_api':35,'permissions':0,'activities':9,'exported_activities':1,'java_classes':756,'jni_exports':126,'native_sha256':v.NATIVE,'native_source_count':331,'all_native_source_modes_verified':True,'old_fallback_unchanged':True,'previous_next_unchanged':True,'same_next_signer':True,'previous_apk_sha256':v.PREV_APK,'previous_core_sha256':v.PREV_CORE,'data_migration':False,'network':False,'physical_install_tested':False,'source_remote_commit':REMOTE,'source_remote_tree':TREE,**v.g.review_binding(r,review_sha,b'',v.PREV_KEY)};want['next_manifest_axml_sha256']=v.NEXT_AXML
    req(set(want)==AUDIT_KEYS-{'native_data_offset'}and all(type(d[k])is type(x)and d[k]==x for k,x in want.items()),'exact same Next27 signed reviewed scope and remote tree')
    req(type(d['native_data_offset'])is int and 0<d['native_data_offset']<b.CAP_APK and d['native_data_offset']%16384==0,'exact bounded native archive offset')
    return d

def metadata(old,r,d,audit_sha,apk_size,review_sha):
    req(type(apk_size)is int and 0<apk_size<=b.CAP_APK,'actual signed APK size')
    exact_product_fields(r);req(b.fullhash(review_sha),'exact reviewed record hash')
    bind={'version':VERSION,'previous_version':'0.26.0','previous_core_sha256':v.PREV_CORE,'previous_apk_sha256':v.PREV_APK,'apk_sha256':d['apk_sha256'],'apk_bytes':apk_size,'apk_audit_sha256':audit_sha,'review_sha256':review_sha,'reviewed_java_list_sha256':JAVA,'reviewed_source_manifest_sha256':v.ORIGINAL,'reviewed_dex_sha256':DEX,'reviewed_dex_bytes':828628,'reviewed_dex_classlist_sha256':CLASS,'apk_manifest_axml_sha256':v.NEXT_AXML,'apk_resources_sha256':v.RESOURCES,'apk_java_classes':756,'apk_native_data_offset':d['native_data_offset'],'source_commit':LOCAL,'source_tree':TREE,'source_remote_commit':REMOTE,'source_remote_tree':TREE,'scope':'Original Rust engine native companion; separate typed-control C ABI, not a second active game engine. Same existing Next test app update from 0.26, not original 0.24 upgrade. No physical install/performance or Minecraft Java/modpack compatibility claim.'}
    m={**old,**bind};req(set(m)==set(old)and m['schema_version']==3 and m['state']=='review_bound_same_next_update'and m['release_channel']=='next_test_same_package_update','version-only exact existing schema3 field set')
    req(m['same_next_signer']is True and m['signer_sha256']==v.PREV_CERT and m['signer_public_key_sha256']==v.PREV_KEY and m['previous_next_unchanged']is True and m['native_unchanged']is True and m['data_migration']is False and m['upgrade_0_24']is False and m['physical_install_tested']is False,'same prior signer/native/no migration/physical claims')
    return m

def payload(a):
    r,old,data,count=preflight(a,True);raw=b.pin(a.audit,a.audit_sha,8192);d=audit_shape(raw,r,a.apk_sha,a.audit_sha,a.review_sha)
    # Repeat actual read-only exact signed artifact verification including
    # official v3 same public cert/key, prior assets, exact full DEX/source,
    # binary manifest/resources, native/source/tree. No fabricated audit.
    actual=v.signed(a);req(v.g.exact(actual,d),'actual .27 signed audit equals supplied exact JSON')
    apk_raw=b.pin(a.apk,a.apk_sha,b.CAP_APK);m=metadata(old,r,d,a.audit_sha,len(apk_raw),a.review_sha)
    data=dict(data);data['README.txt']=(README,0o644);data['manifest.json']=(b.canonical(m),0o644)
    req(len(data)==339 and sum(len(x)for x,_ in data.values())<=b.CAP_CORE,'exact unchanged Core member set and cap')
    return data,m

def artifact_path(path,repo):
    pth=Path(path);req(pth.name==NAME and not pth.resolve().is_relative_to(repo.resolve())and not pth.resolve().is_relative_to(H),'exact external .27 Core filename');return pth

def build(a):
    req(a.explicit_reviewed_next_update_assembly,'explicit future reviewed .27 Core assembly authorization required')
    data,m=payload(a);out=artifact_path(a.out,a.repo);req(not os.path.lexists(out)and out.parent.is_dir(),'new output only no overwrite')
    fd,tmpname=tempfile.mkstemp(prefix=out.name+'.',suffix='.tmp',dir=out.parent);os.close(fd);tmp=Path(tmpname)
    try:
        with zipfile.ZipFile(tmp,'w',allowZip64=False)as z:b.deterministic_write(z,data)
        raw=b.read(tmp,b.CAP_CORE)
        with tempfile.TemporaryDirectory(prefix='core27-reextract.',dir=out.parent)as ex:b.verify_data(raw,data,ex)
        os.link(tmp,out);req(b.read(out,b.CAP_CORE)==raw,'final output exact staged bytes')
    finally:tmp.unlink(missing_ok=True)
    return result(raw,m)

def verify(a):
    data,m=payload(a);path=artifact_path(a.bundle,a.repo);raw=b.pin(path,a.bundle_sha,b.CAP_CORE)
    with tempfile.TemporaryDirectory(prefix='core27-verify.',dir=path.parent)as ex:b.verify_data(raw,data,ex)
    req(b.pin(path,a.bundle_sha,b.CAP_CORE)==raw,'archive unchanged while verifying');return result(raw,m)

def result(raw,m):
    return {'status':'ok','scope':'same_next_027_core_update_verified_not_phone','version':VERSION,'previous_version':'0.26.0','artifact_name':NAME,'sha256':sha(raw),'bytes':len(raw),'entries':339,'source_count':331,'executable_source_count':44,'typed_dependency_count':25,'jni_exports':126,'apk_sha256':m['apk_sha256'],'apk_audit_sha256':m['apk_audit_sha256'],'review_sha256':m['review_sha256'],'source_commit':LOCAL,'source_remote_commit':REMOTE,'source_tree':TREE,'native_unchanged':True,'same_next_signer':True,'previous_version_artifacts_unchanged':True,'physical_install_tested':False,'network':False}

def arguments(q,final=False):
    # Same immutable prior inputs as exact signed gate. Preflight can run
    # independently without reviewer record; final cannot.
    v.arguments(q,final)
    if not final:
        for n in ('repo','java-list'):q.add_argument('--'+n,type=Path,required=True)
        for n in ('remote-repo','review'):q.add_argument('--'+n,type=Path)
        q.add_argument('--review-sha')
    else:q.add_argument('--audit',type=Path,required=True);q.add_argument('--audit-sha',required=True)

def main():
    ap=argparse.ArgumentParser(description=__doc__);sub=ap.add_subparsers(dest='command',required=True)
    for mode in ('preflight','assemble-reviewed-next-update','verify-reviewed-next-update'):
        q=sub.add_parser(mode);arguments(q,mode!='preflight')
        if mode=='assemble-reviewed-next-update':q.add_argument('--out',type=Path,required=True);q.add_argument('--explicit-reviewed-next-update-assembly',action='store_true')
        if mode=='verify-reviewed-next-update':q.add_argument('--bundle',type=Path,required=True);q.add_argument('--bundle-sha',required=True)
    a=ap.parse_args()
    try:print(json.dumps({'preflight':preflight_result,'assemble-reviewed-next-update':build,'verify-reviewed-next-update':verify}[a.command](a),indent=2,sort_keys=True))
    except(ValueError,KeyError,TypeError,OSError,RuntimeError,UnicodeError,struct.error,zipfile.BadZipFile,subprocess.SubprocessError)as e:print('Next27 Core gate rejected: '+type(e).__name__+': '+str(e),file=sys.stderr);return 2
    return 0
if __name__=='__main__':raise SystemExit(main())
