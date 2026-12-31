#!/usr/bin/env python3
"""Exact .26 same-Next Core companion gate. No key/sign/install/network.
Actual assembly needs separately authorized explicit flag and actual signed
APK+review+audit+already verified public Git tree; no fixture packaging route.
"""
import argparse,hashlib,importlib.util,json,os,stat,struct,subprocess,sys,tempfile,zipfile
from pathlib import Path
# Disable Git transport and implicit promisor fetches inside this local-only tool.
os.environ['GIT_ALLOW_PROTOCOL']=''
os.environ['GIT_NO_LAZY_FETCH']='1'
os.environ['GIT_TERMINAL_PROMPT']='0'
H=Path(__file__).resolve().parent;N=H.parent

def pinned_module(path,digest,name):
    if hashlib.sha256(path.read_bytes()).hexdigest()!=digest:raise RuntimeError('pinned dependency differs: '+path.name)
    sp=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(sp);sp.loader.exec_module(m);return m
b=pinned_module(N/'release-025-next-core/assemble.py','9817c527bb1292b3608aa5b4bcf1f53555f7ec6dcc0e8f3c39ffaa4573941ee4','prior_core')
u=pinned_module(N/'release-026-next-update-gate/gate.py','32c806c81cc8f24a496ce46ec7785acb045d2da878680fe2e1bc5681d0c020a2','next_update')
p=u.p;req=b.require;sha=b.sha
REVIEW='116f272ae261b749526fb0fe8dda885210a9b8445e8cd09500f6194353f05fb9'
LOCAL='b6b356e153dfa37c1ab32e09f7b16fe8c97c0512';REMOTE='80ba47d884677b0bed21fe47ac6cbe92a7079649';TREE='68d0d2e08b53a325efe0daef63d7d81daa7a3f81'
JAVA='b7346319a913d30329f4d8b5b00902ce07de22e63a10c63e020b8817c067b2de';DEX='ac1b51a08d35681095ce543bf432308712b4234cae81c3a105fd082118ce9566';CLASSES='0b94c9a7f71ca9d8c354cbfbee6d16821902c9cef35691ed2c56d59642b9b644'
NAME='OpenCoreNativeCoreNext-0.26.0-arm64.zip';VERSION='0.26.0';SCOPE='same_next_signed_update_not_original_024_upgrade_not_phone'
ADDITIONAL_AUDIT={'previous_version','previous_next_unchanged','same_next_signer','previous_apk_sha256','previous_core_sha256'}
AUDIT_KEYS=b.AUDIT_KEYS|ADDITIONAL_AUDIT
ADDITIONAL_META={'previous_version','previous_apk_sha256','same_next_signer','previous_next_unchanged','native_unchanged','apk_resources_sha256'}
README=("OpenCore Native Core Next 0.26.0; companion to the same-package same-signer io.opencore.voxelpreview.next test-app update from 0.25; not an upgrade of the original 0.24.\n"
        "Android ARM64 API29+. One original Rust engine preview JNI and separate reusable typed-control ABI; native source and library bytes unchanged from 0.25 Next.\n"
        "Exact pinned native sources and licenses; no worlds, keys or private data in this allowlisted archive.\n"
        "No data migration, automatic update, network reporting, physical device install, FPS, memory, power or Minecraft Java/modpack compatibility claim. See manifest.json.\n").encode()

def exact_review(a):
    req(a.review_sha==REVIEW,'exact independent final review record pin')
    r=u.review(a.review,a.review_sha)
    req(r['source_commit']==LOCAL and r['source_tree']==TREE and r['java_list_sha256']==JAVA and r['dex_sha256']==DEX and r['dex_bytes']==819488 and r['dex_classlist_sha256']==CLASSES and r['dex_class_count']==749,'exact reviewed final product/DEX/source')
    return r

def remote_proof(a,r,java,manifest):
    # No fetch/network. The reviewer supplied an already-fetched independent
    # public bare repository. Only exact commit/tree and pinned blobs read.
    root=a.remote_repo.resolve();req(root!=a.repo.resolve() and root.is_dir()and not a.remote_repo.is_symlink(),'distinct independent public Git evidence repository')
    req(b.git(root,'rev-parse','--is-bare-repository').decode().strip()=='true','independent bare public repository')
    req(b.git(root,'cat-file','-t',REMOTE).decode().strip()=='commit'and b.git(root,'rev-parse',REMOTE+'^{tree}').decode().strip()==TREE,'exact independently verified public commit/tree')
    # The independent bare snapshot may intentionally be blobless. The
    # cryptographically identical full tree OID binds the exact blob and
    # modes already checked in the reviewed local commit, without running
    # a lazy remote fetch or claiming public blobs were downloaded here.
    req(b.git(root,'cat-file','-t',TREE).decode().strip()=='tree' and r['source_tree']==TREE,'same exact committed public tree')
    return {'source_remote_commit':REMOTE,'source_remote_tree':TREE}

def preflight(a):
    r=exact_review(a);r2,prior,cz,d,java,nextxml,native=u.verify_reviewed(a);req(u.g.exact(r,r2),'same exact approved record')
    manifest=u.g.pin(a.android/'AndroidManifest.xml',r['source_manifest_sha256'],16384)
    remote=remote_proof(a,r,java,manifest)
    # Independent canonical packer's closure rules, including exact source
    # text/modes and whitelist, on the prior actual signed Core source bytes.
    context=b.pins();leaves=b.load_stage(a.native_stage,context)
    req(b.link_bytes(a.native,a.native_rebuild_b)==native,'canonical independent native A/B match')
    raw=b.pin(a.prev_core,u.PREV_CORE,b.CAP_CORE)
    z=b.zip_open(raw,b.CORE_META|{'source/'+n for n in leaves},b.CAP_CORE)
    expect={'README.txt':0o644,'manifest.json':0o644,b.NP:0o644,b.TP:0o644,b.HP:0o644,**{'licenses/'+n:0o644 for n in b.LICENSES},**{'source/'+n:context[2][n]for n in leaves}}
    req(len(expect)==339 and set(z.namelist())==set(expect),'exact prior Core member set')
    data={}
    for i in z.infolist():
        n=i.filename;mode=expect[n];v=z.read(i)
        req(i.date_time==b.TIME and i.create_system==3 and i.external_attr>>16==(stat.S_IFREG|mode)and i.extra==b''and i.comment==b''and i.compress_type==zipfile.ZIP_DEFLATED,'prior canonical member metadata')
        if n.startswith('source/'):req(v==leaves[n[7:]],'exact same native source bytes/modes')
        data[n]=(v,mode)
    # No actual new Core generated in preflight. Canonical prior metadata and
    # whole exact hash already pinned; no prior binary rebuilt here.
    req(not z.comment and z.read(b.NP)==native and sha(z.read(b.TP))==b.TYPED and sha(z.read(b.HP))==b.HEADER and z.read(b.HP)==leaves[b.PREFIX+'typed-core-api/typed_core.h'],'same native and typed ABI/header')
    req(len(p.elf(z.read(b.TP))['exports'])==24,'exact typed ABI24')
    for n,h in b.LICENSES.items():req(sha(z.read('licenses/'+n))==h and prior.read('assets/license/'+n)==z.read('licenses/'+n),'exact prior Rust licenses')
    req(prior.read('assets/license/LICENSE-OpenCore-Apache-2.0')==leaves[b.PROJECT_LICENSE],'exact project license')
    old=u.p.loads(z.read('manifest.json'))
    req(old['typed_dependency_count']==sum(b.typed_dep(n)for n in leaves)==25,'unchanged typed dependency25')
    req(old['state']=='review_bound_next_test'and old['version']=='0.25.0'and old['application_id']==u.PKG and old['schema_version']==2 and old['source_tree']==u.PREV_TREE and old['source_remote_commit']==u.PREV_REMOTE and old['signer_sha256']==u.PREV_CERT and old['signer_public_key_sha256']==u.PREV_PUBLIC_KEY,'exact prior known Core semantics')
    req(sha(b.read(a.prev_apk,b.CAP_APK))==u.PREV_APK and sha(b.read(a.prev_core,b.CAP_CORE))==u.PREV_CORE and sha(b.read(a.old24_apk,b.CAP_APK))==u.g.OLDAPK and sha(b.read(a.old24_core,b.CAP_CORE))==u.g.OLDCORE,'all prior artifacts immutable recheck')
    return r,remote,old,data

def audit_shape(raw,r,apk_sha,audit_sha):
    req(b.fullhash(apk_sha)and b.fullhash(audit_sha) and apk_sha not in {u.PREV_APK,u.g.OLDAPK},'distinct new actual signed artifact hash')
    req(sha(raw)==audit_sha,'exact supplied signed audit pin')
    d=b.loads(raw);req(type(d)is dict and set(d)==AUDIT_KEYS,'exact .26 signed audit keys')
    want={'status':'ok','scope':SCOPE,'package':u.PKG,'version':VERSION,'previous_version':'0.25.0','apk_sha256':apk_sha,'signer_sha256':u.PREV_CERT,'signer_public_key_sha256':u.PREV_PUBLIC_KEY,
          'min_api':29,'target_api':35,'permissions':0,'activities':9,'exported_activities':1,'java_classes':749,'jni_exports':126,'native_sha256':u.NATIVE,'native_source_count':331,'all_native_source_modes_verified':True,'old_fallback_unchanged':True,'previous_next_unchanged':True,'same_next_signer':True,'previous_apk_sha256':u.PREV_APK,'previous_core_sha256':u.PREV_CORE,'data_migration':False,'network':False,'physical_install_tested':False,
          **u.g.review_binding(r,REVIEW,b'',u.PREV_PUBLIC_KEY)}
    want['next_manifest_axml_sha256']=u.NEXT_AXML
    req(set(want)==AUDIT_KEYS-{'native_data_offset'} and all(type(d[k])is type(v)and d[k]==v for k,v in want.items()),'exact .26 reviewed signed scope and prior-signature binding')
    req(type(d['native_data_offset'])is int and 0<d['native_data_offset']<b.CAP_APK and d['native_data_offset']%16384==0,'exact bounded native archive alignment')
    return d

def metadata(old,r,remote,d,audit_sha,apk_size):
    # Prior manifest came from exact actual .25 Core. Retain every old native,
    # ABI, and typed/license/build field; change only source/package release
    # binding and explicit same-signer previous-artifact semantics.
    req(type(apk_size)is int and 0<apk_size<=b.CAP_APK,'actual signed APK size')
    req(remote=={'source_remote_commit':REMOTE,'source_remote_tree':TREE},'exact public source proof')
    req(not (set(old)&ADDITIONAL_META),'no previous unknown metadata extensions')
    bind={'schema_version':3,'version':VERSION,'previous_version':'0.25.0','previous_core_sha256':u.PREV_CORE,'previous_apk_sha256':u.PREV_APK,
          'release_channel':'next_test_same_package_update','state':'review_bound_same_next_update','same_next_signer':True,'previous_next_unchanged':True,'native_unchanged':True,
          'apk_sha256':d['apk_sha256'],'apk_bytes':apk_size,'apk_audit_sha256':audit_sha,'review_sha256':REVIEW,'reviewed_java_list_sha256':r['java_list_sha256'],'reviewed_source_manifest_sha256':r['source_manifest_sha256'],'reviewed_dex_sha256':r['dex_sha256'],'reviewed_dex_bytes':r['dex_bytes'],'reviewed_dex_classlist_sha256':r['dex_classlist_sha256'],'apk_manifest_axml_sha256':u.NEXT_AXML,'apk_resources_sha256':u.RESOURCES,'apk_java_classes':749,'apk_native_data_offset':d['native_data_offset'],'source_commit':LOCAL,'source_tree':TREE,**remote,
          'scope':'Original Rust engine native companion; separate typed-control C ABI, not a second active game engine. Same existing Next test app update from 0.25, not original 0.24 upgrade. No physical install/performance or Minecraft Java/modpack compatibility claim.'}
    m={**old,**bind};req(set(m)==set(old)|ADDITIONAL_META,'exact versioned metadata additions')
    req(m['data_migration']is False and m['upgrade_0_24']is False and m['physical_install_tested']is False and m['signer_sha256']==u.PREV_CERT and m['signer_public_key_sha256']==u.PREV_PUBLIC_KEY,'preserve previous next signer and no migration/physical claims')
    return m

def payload(a):
    r,remote,old,data=preflight(a)
    raw=b.pin(a.audit,a.audit_sha,8192);d=audit_shape(raw,r,a.apk_sha,a.audit_sha)
    # Re-run actual official APK verification and exact reviewed DEX, native,
    # manifest/resources, unchanged previous artifacts, full current source.
    # No trust in externally supplied JSON alone.
    actual=u.signed(a);req(u.g.exact(d,actual),'actual signed APK independent re-audit matches exact supplied record')
    apk_raw=b.pin(a.apk,a.apk_sha,b.CAP_APK)
    m=metadata(old,r,remote,d,a.audit_sha,len(apk_raw))
    data=dict(data);data['README.txt']=(README,0o644);data['manifest.json']=(b.canonical(m),0o644)
    req(len(data)==339 and sum(len(v)for v,_ in data.values())<=b.CAP_CORE,'exact same Core 339 member set')
    return data,m

def artifact_path(path,repo):
    pth=Path(path);req(pth.name==NAME and not pth.resolve().is_relative_to(repo.resolve())and not pth.resolve().is_relative_to(H),'exact external .26 Next Core filename');return pth

def build(a):
    req(a.explicit_reviewed_next_update_assembly,'explicit future reviewed .26 Core assembly authorization required')
    data,m=payload(a);out=artifact_path(a.out,a.repo)
    req(not os.path.lexists(out)and out.parent.is_dir(),'new output only, no overwrite')
    fd,tmpname=tempfile.mkstemp(prefix=out.name+'.',suffix='.tmp',dir=out.parent);os.close(fd);tmp=Path(tmpname)
    try:
        with zipfile.ZipFile(tmp,'w',allowZip64=False)as z:b.deterministic_write(z,data)
        raw=b.read(tmp,b.CAP_CORE)
        with tempfile.TemporaryDirectory(prefix='core-next-update-reextract.',dir=out.parent)as ex:b.verify_data(raw,data,ex)
        os.link(tmp,out);req(b.read(out,b.CAP_CORE)==raw,'final output bytes match verified staged bytes')
    finally:tmp.unlink(missing_ok=True)
    return result(raw,m)

def verify(a):
    data,m=payload(a);pth=artifact_path(a.bundle,a.repo);raw=b.pin(pth,a.bundle_sha,b.CAP_CORE)
    with tempfile.TemporaryDirectory(prefix='core-next-update-verify.',dir=pth.parent)as ex:b.verify_data(raw,data,ex)
    req(b.pin(pth,a.bundle_sha,b.CAP_CORE)==raw,'exact Core unchanged during verification')
    return result(raw,m)

def result(raw,m):
    return {'status':'ok','scope':'same_next_core_update_verified_not_phone','version':VERSION,'previous_version':'0.25.0','artifact_name':NAME,'sha256':sha(raw),'bytes':len(raw),'entries':339,'source_count':331,'executable_source_count':44,'typed_dependency_count':25,'jni_exports':126,'apk_sha256':m['apk_sha256'],'apk_audit_sha256':m['apk_audit_sha256'],'review_sha256':REVIEW,'source_commit':LOCAL,'source_remote_commit':REMOTE,'source_tree':TREE,'native_unchanged':True,'same_next_signer':True,'previous_version_artifacts_unchanged':True,'physical_install_tested':False,'network':False}

def preflight_result(a):
    r,remote,old,data=preflight(a)
    return {'status':'ok','scope':'actual_prior_core_and_approved_026_source_review_preflight_no_apk_or_core_build','previous_core_sha256':u.PREV_CORE,'previous_apk_sha256':u.PREV_APK,'source_count':331,'executable_source_count':44,'typed_dependency_count':25,'entries':len(data),'native_unchanged':True,'jni_exports':126,'review_sha256':REVIEW,'source_commit':LOCAL,'source_tree':TREE,**remote,'java_source_count':88,'reviewed_dex_classes':749,'same_next_signer_expected':True,'same_next_public_key_expected':True,'physical_install_tested':False,'new_apk_verified':False,'built_core':False,'network':False}

def arguments(q,final=False):
    for n in ('old24-apk','old24-core','prev-apk','prev-core','tools','native','native-rebuild-b','native-stage','android','repo','remote-repo','review','java-list'):q.add_argument('--'+n,type=Path,required=True)
    q.add_argument('--review-sha',required=True)
    if final:
        for n in ('apk','audit','classlist'):q.add_argument('--'+n,type=Path,required=True)
        for n in ('apk-sha','audit-sha'):q.add_argument('--'+n,required=True)

def main():
    ap=argparse.ArgumentParser(description=__doc__);sub=ap.add_subparsers(dest='command',required=True)
    for mode in ('preflight','assemble-reviewed-next-update','verify-reviewed-next-update'):
        q=sub.add_parser(mode);arguments(q,mode!='preflight')
        if mode=='assemble-reviewed-next-update':q.add_argument('--out',type=Path,required=True);q.add_argument('--explicit-reviewed-next-update-assembly',action='store_true')
        if mode=='verify-reviewed-next-update':q.add_argument('--bundle',type=Path,required=True);q.add_argument('--bundle-sha',required=True)
    a=ap.parse_args()
    try:print(json.dumps({'preflight':preflight_result,'assemble-reviewed-next-update':build,'verify-reviewed-next-update':verify}[a.command](a),indent=2,sort_keys=True))
    except (ValueError,KeyError,TypeError,OSError,RuntimeError,UnicodeError,struct.error,zipfile.BadZipFile,subprocess.SubprocessError)as e:print('Next update Core gate rejected: '+type(e).__name__+': '+str(e),file=sys.stderr);return 2
    return 0
if __name__=='__main__':raise SystemExit(main())
