#!/usr/bin/env python3
"""Hostile source/ZIP/review/Git-binding tests; never builds or signs an APK."""
import argparse,copy,importlib.util,io,os,shutil,stat,subprocess,tempfile,warnings,zipfile
from pathlib import Path
from types import SimpleNamespace
HERE=Path(__file__).resolve().parent
spec=importlib.util.spec_from_file_location('gate',HERE/'assemble.py');g=importlib.util.module_from_spec(spec);spec.loader.exec_module(g)
checks=[]
def reject(name,fn):
    try:fn()
    except (ValueError,KeyError,TypeError,OSError,RuntimeError,UnicodeError,zipfile.BadZipFile,subprocess.SubprocessError):checks.append(name)
    else:raise AssertionError('accepted hostile case '+name)
def encode_zip(data,alter=None):
    o=io.BytesIO()
    with zipfile.ZipFile(o,'w',allowZip64=False) as z:
        if alter is None:g.deterministic_write(z,data)
        else:
            for n,(b,mode) in data.items():
                i=zipfile.ZipInfo(n,g.TIME);i.create_system=3;i.external_attr=(stat.S_IFREG|mode)<<16;i.compress_type=zipfile.ZIP_DEFLATED
                alter(i,n)
                z.writestr(i,b,compress_type=i.compress_type,compresslevel=9)
    return o.getvalue()
def verify_mut(raw,data,root,name):
    p=root/name;p.mkdir()
    reject(name,lambda:g.verify_data(raw,data,p))
def synthetic_review():
    return dict(schema_version=1,package=g.PACKAGE,version=g.VERSION,mode='separate_next_test',
        source_manifest_sha256='1'*64,java_list_sha256='2'*64,dex_sha256='3'*64,dex_bytes=200,dex_classlist_sha256='4'*64,dex_class_count=700,
        native_sha256=g.NATIVE,native_closure_sha256=g.CLOSURE,native_modes_sha256=g.MODES,native_exports_sha256=g.EXPORTS,source_commit='5'*40,source_tree='6'*40)
def synthetic_audit(r):
    return dict(status='ok',scope='distinct_next_test_not_upgrade_not_phone',package=g.PACKAGE,version=g.VERSION,apk_sha256='7'*64,signer_sha256='8'*64,min_api=29,target_api=35,permissions=0,activities=9,exported_activities=1,java_classes=r['dex_class_count'],jni_exports=126,native_sha256=g.NATIVE,native_data_offset=16384,native_source_count=331,all_native_source_modes_verified=True,old_fallback_unchanged=True,data_migration=False,network=False,physical_install_tested=False,
        review_sha256='9'*64,source_commit=r['source_commit'],source_tree=r['source_tree'],source_manifest_sha256=r['source_manifest_sha256'],java_list_sha256=r['java_list_sha256'],dex_sha256=r['dex_sha256'],dex_bytes=r['dex_bytes'],dex_classlist_sha256=r['dex_classlist_sha256'],native_closure_sha256=g.CLOSURE,native_modes_sha256=g.MODES,native_exports_sha256=g.EXPORTS,signer_public_key_sha256='a'*64,next_manifest_axml_sha256='b'*64)
def git(repo,*args):
    return subprocess.check_output(['git','-C',str(repo),*args],stderr=subprocess.DEVNULL).decode().strip()
def local_commit(repo):
    git(repo,'add','-A');git(repo,'-c','user.name=Core Gate Synthetic','-c','user.email=fixture@example.invalid','commit','-qm','Synthetic local gate test only')
    return git(repo,'rev-parse','HEAD'),git(repo,'rev-parse','HEAD^{tree}')
def git_fixture(root,context,leaves,source_stage,r):
    repo=root/'synthetic-git';repo.mkdir();git(repo,'init','-q')
    shutil.copytree(Path(source_stage)/'native-evaluation',repo/'native-evaluation')
    jroot=repo/'native-evaluation/voxel-opt/android/src/io/opencore/voxelpreview';jroot.mkdir(parents=True)
    j={}
    for i in range(87):
        n='SyntheticGate%03d'%i;b=('package io.opencore.voxelpreview; final class '+n+' {}\n').encode();(jroot/(n+'.java')).write_bytes(b);j['io/opencore/voxelpreview/'+n+'.java']=g.sha(b)
    jl=''.join(f'{j[n]}  {n}\n' for n in sorted(j)).encode()
    mf=repo/'native-evaluation/voxel-opt/android/AndroidManifest.xml';mf.write_bytes(b'<manifest package="synthetic.local.fixture.only"/>\n')
    r=dict(r,java_list_sha256=g.sha(jl),source_manifest_sha256=g.sha(mf.read_bytes()))
    commit,tree=local_commit(repo);r.update(source_commit=commit,source_tree=tree)
    assert g.commit_inputs(repo,r,jl,context[1],context[2],leaves,commit,tree)==(commit,tree)
    # Synthetic Git objects only. No remote exists and no final approval.
    reject('git_remote_tree_mismatch',lambda:g.commit_inputs(repo,r,jl,context[1],context[2],leaves,commit,'f'*40))
    jpath=jroot/'SyntheticGate000.java';original=jpath.read_bytes();jpath.write_bytes(original+b'// altered\n')
    badc,badt=local_commit(repo);bad=dict(r,source_commit=badc,source_tree=badt)
    reject('git_java_content_mismatch',lambda:g.commit_inputs(repo,bad,jl,context[1],context[2],leaves,badc,badt))
    jpath.write_bytes(original);exe=next(n for n,m in context[2].items()if m==0o755);(repo/exe).chmod(0o644)
    badc,badt=local_commit(repo);bad=dict(r,source_commit=badc,source_tree=badt)
    reject('git_native_mode_mismatch',lambda:g.commit_inputs(repo,bad,jl,context[1],context[2],leaves,badc,badt))
    (repo/exe).chmod(0o755);extra=jroot/'Unreviewed.java';extra.write_bytes(b'package io.opencore.voxelpreview; final class Unreviewed {}')
    badc,badt=local_commit(repo);bad=dict(r,source_commit=badc,source_tree=badt)
    reject('git_extra_java_entry',lambda:g.commit_inputs(repo,bad,jl,context[1],context[2],leaves,badc,badt))
    extra.unlink();n=g.PREFIX+'voxel-opt/native/build.sh';p=repo/n;p.write_bytes(p.read_bytes()+b'\n# changed pinned build\n')
    badc,badt=local_commit(repo);bad=dict(r,source_commit=badc,source_tree=badt)
    reject('git_native_content_mismatch',lambda:g.commit_inputs(repo,bad,jl,context[1],context[2],leaves,badc,badt))
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('stage','native-a','native-b','previous-core','fixture-a','fixture-b','scratch'):p.add_argument('--'+n,type=Path,required=True)
    a=p.parse_args();a.scratch.mkdir(parents=True,exist_ok=True);assert not a.scratch.resolve().is_relative_to(g.REPO.resolve())
    c=g.pins();leaves=g.load_stage(a.stage,c);data,meta=g.payload(a,True)
    assert len(data)==339 and meta['typed_dependency_count']==25 and meta['state']=='WIP_FIXTURE_NO_APK_OR_REVIEW'
    assert all(meta[k]is None for k in ('apk_sha256','apk_bytes','review_sha256','apk_audit_sha256','source_commit','source_remote_commit','source_tree','source_remote_tree','signer_sha256','signer_public_key_sha256'))
    ra=g.read(a.fixture_a,g.CAP_CORE);rb=g.read(a.fixture_b,g.CAP_CORE);assert ra==rb and g.verify_archive(a.fixture_a,data,True)==g.sha(ra)
    with tempfile.TemporaryDirectory(prefix='core-gate-tests.',dir=a.scratch) as tmp:
        root=Path(tmp);st=root/'stage';shutil.copytree(a.stage,st)
        exe=next(n for n,m in c[2].items() if m==0o755);ep=st/exe;ep.chmod(0o644)
        reject('stage_wrong_mode',lambda:g.load_stage(st,c));ep.chmod(0o755)
        x=st/'native-evaluation/unlisted.txt';x.write_text('unlisted');reject('stage_extra_file',lambda:g.load_stage(st,c));x.unlink()
        x=st/'native-evaluation/unlisted-directory';x.mkdir();reject('stage_extra_directory',lambda:g.load_stage(st,c));x.rmdir()
        n=next(iter(leaves));x=st/n;old=x.read_bytes();mode=c[2][n];x.unlink();x.symlink_to(a.stage/n)
        reject('stage_source_symlink',lambda:g.load_stage(st,c));x.unlink();x.write_bytes(old+b'X');x.chmod(mode)
        reject('stage_source_drift',lambda:g.load_stage(st,c));x.write_bytes(old)
        x=st/'source-modes.tsv';old=x.read_bytes();x.write_bytes(old+b'\n')
        reject('stage_mode_manifest_drift',lambda:g.load_stage(st,c));x.write_bytes(old)
        reject('native_same_file',lambda:g.link_bytes(a.native_a,a.native_a))
        x=root/'native-hardlink';os.link(a.native_a,x);reject('native_same_inode',lambda:g.link_bytes(a.native_a,x));x.unlink()
        x=root/'wrong-native.so';b=bytearray(g.read(a.native_b,4*g.CAP_FILE));b[-1]^=1;x.write_bytes(b)
        reject('native_wrong_bytes',lambda:g.link_bytes(a.native_a,x))
        x=root/'wrong-prior.zip';b=bytearray(g.read(a.previous_core,g.CAP_CORE));b[-1]^=1;x.write_bytes(b)
        reject('prior_core_pin',lambda:g.prior_inputs(x,c,leaves))
        reject('obvious_credential',lambda:g.source_text(b'-----BEGIN PRIVATE KEY-----','synthetic'))
        reject('nontext_source',lambda:g.source_text(b'abc\0def','synthetic'))
        reject('existing_output',lambda:g.assemble(a.fixture_a,data,True))
        reject('fixture_final_name',lambda:g.assemble(root/g.FINAL_NAME,data,True))
        reject('fixture_relabel_verify',lambda:g.verify_archive(root/g.FINAL_NAME,data,True))
        # Exact actual member set/metadata/byte tests; no APK content.
        extra=dict(data);extra['source/unlisted.txt']=(b'x',0o644)
        verify_mut(encode_zip(extra),data,root,'zip_extra')
        missing=dict(data);missing.pop('README.txt');verify_mut(encode_zip(missing),data,root,'zip_missing')
        traversal=dict(data);traversal['../README.txt']=traversal.pop('README.txt');verify_mut(encode_zip(traversal),data,root,'zip_traversal')
        wrong=dict(data);q='source/'+exe;wrong[q]=(wrong[q][0],0o644);verify_mut(encode_zip(wrong),data,root,'zip_mode')
        wrong=dict(data);q='source/'+n;wrong[q]=(wrong[q][0]+b'x',wrong[q][1]);verify_mut(encode_zip(wrong),data,root,'zip_source_drift')
        wrong=dict(data);m=dict(meta,apk_sha256='7'*64,state='review_bound_next_test');wrong['manifest.json']=(g.canonical(m),0o644);verify_mut(encode_zip(wrong),data,root,'zip_fabricated_review')
        verify_mut(encode_zip(data,lambda i,n:setattr(i,'date_time',(2001,1,1,0,0,0)) if n=='README.txt' else None),data,root,'zip_timestamp')
        verify_mut(encode_zip(data,lambda i,n:setattr(i,'comment',b'bad') if n=='README.txt' else None),data,root,'zip_comment')
        verify_mut(encode_zip(data,lambda i,n:setattr(i,'external_attr',(stat.S_IFLNK|0o777)<<16) if n=='README.txt' else None),data,root,'zip_symlink')
        verify_mut(encode_zip(data,lambda i,n:setattr(i,'compress_type',zipfile.ZIP_STORED) if n=='README.txt' else None),data,root,'zip_wrong_method')
        o=io.BytesIO()
        with warnings.catch_warnings():
            warnings.simplefilter('ignore',UserWarning)
            with zipfile.ZipFile(o,'w')as z:g.deterministic_write(z,data);z.writestr('README.txt',b'duplicate')
        verify_mut(o.getvalue(),data,root,'zip_duplicate')
        verify_mut(ra[:-16],data,root,'zip_truncated')
        verify_mut(ra+b'UNDECLARED_TRAILING_BYTES',data,root,'zip_trailing_bytes')
        # Modify one local/central member filename to embed a NUL.
        # Direct ZIP metadata oracle also rejects the original truncated name.
        o=io.BytesIO()
        with zipfile.ZipFile(o,'w')as z:z.writestr('NAME.TXT',b'x')
        nul=o.getvalue().replace(b'NAME.TXT',b'NAME\0TXT')
        reject('zip_embedded_nul_name',lambda:g.zip_open(nul,{'NAME'},1024))
        o=io.BytesIO()
        with zipfile.ZipFile(o,'w',allowZip64=False)as z:
            for n,(b,mode) in data.items():
                i=zipfile.ZipInfo(n,g.TIME);i.create_system=3;i.external_attr=(stat.S_IFREG|mode)<<16;i.compress_type=zipfile.ZIP_DEFLATED
                z.writestr(i,b,compress_type=zipfile.ZIP_DEFLATED,compresslevel=1)
        assert o.getvalue()!=ra;verify_mut(o.getvalue(),data,root,'zip_noncanonical_compression')
        # Synthetic schema inputs are NOT approvals and cannot build a final
        # companion because no actual audited signed Next APK is provided.
        r=synthetic_review();assert g.approved_review(g.canonical(r))==r
        for key,val in [('schema_version',True),('package','io.opencore.voxelpreview'),('version','0.24.0'),('mode','common'),('native_sha256','a'*64),('native_modes_sha256','a'*64),('dex_bytes',True),('source_tree','bad')]:
            bad=dict(r,**{key:val});reject('review_'+key,lambda bad=bad:g.approved_review(g.canonical(bad)))
        bad=dict(r,extra=True);reject('review_extra',lambda:g.approved_review(g.canonical(bad)))
        reject('review_duplicate_json',lambda:g.approved_review(g.canonical(r).replace(b'"schema_version": 1',b'"schema_version": 1,"schema_version": 1')))
        audit=synthetic_audit(r);assert g.approved_audit(g.canonical(audit),r,'7'*64,'9'*64,'a'*64)==audit
        for key,val in [('scope','upgrade'),('package','io.opencore.voxelpreview'),('version','0.24.0'),('permissions',False),('activities',8),('java_classes',701),('signer_sha256',g.OLD_SIGNER),('native_data_offset',16385),('data_migration',True),('physical_install_tested',True),('apk_sha256','a'*64),('all_native_source_modes_verified',1),('review_sha256','c'*64),('source_commit','c'*40),('source_tree','c'*40),('source_manifest_sha256','c'*64),('java_list_sha256','c'*64),('dex_sha256','c'*64),('dex_bytes',201),('dex_classlist_sha256','c'*64),('native_closure_sha256','c'*64),('native_modes_sha256','c'*64),('native_exports_sha256','c'*64),('signer_public_key_sha256','c'*64),('next_manifest_axml_sha256','bad')]:
            bad=dict(audit,**{key:val});reject('audit_'+key,lambda bad=bad:g.approved_audit(g.canonical(bad),r,'7'*64,'9'*64,'a'*64))
        bad=dict(audit,extra=True);reject('audit_extra',lambda:g.approved_audit(g.canonical(bad),r,'7'*64,'9'*64,'a'*64))
        reject('audit_old_public_key',lambda:g.approved_audit(g.canonical(audit),r,'7'*64,'9'*64,g.OLD_PUBLIC_KEY))
        git_fixture(root,c,leaves,a.stage,r)
        # Explicit final assembly gate rejects before any side effect.
        f=root/g.FINAL_NAME
        cmd=['assemble-reviewed-next','--stage',str(a.stage),'--native-a',str(a.native_a),'--native-b',str(a.native_b),'--previous-core',str(a.previous_core),'--out',str(f)]
        for n in ('apk','audit','review','java-list','repo','tools'):cmd+=['--'+n,str(root/'nonexistent')]
        for n in ('apk-sha','audit-sha','review-sha','public-key','remote-commit','remote-tree'):cmd+=['--'+n,'0'*64]
        assert g.main(cmd)==2 and not f.exists();checks.append('explicit_final_switch_required')
    assert len(checks)==len(set(checks))
    print(g.canonical({'status':'pass','fixture_bytes':len(ra),'fixture_sha256':g.sha(ra),'fixture_entries':339,'synthetic_git_binding_positive':True,'hostile_rejections':len(checks),'cases':checks,'final_signed_apk_or_core_created':False}).decode(),end='')
if __name__=='__main__':main()
