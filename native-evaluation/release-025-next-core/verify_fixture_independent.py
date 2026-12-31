#!/usr/bin/env python3
"""Independent WIP fixture ZIP oracle. Does not import assembler or create final output."""
import argparse,hashlib,json,os,stat,struct,tempfile,zipfile
from pathlib import Path,PurePosixPath
HERE=Path(__file__).resolve().parent;P=HERE.parent/'voxel-opt/release-025-native-preparation/results'
OLD='7cbdb3dc96cfecca995b4a9bf0ca22128b64045c1c6fa7879b01d2cf68ad9834';NATIVE='8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643';CLOSURE='5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d';MODES='bd7d9076727a467a904d47ea322be18206241ad522cb1cb5fc989b10ff287ac8';NAME='WIP-NOT-A-RELEASE-OpenCoreNativeCoreNext-0.25.0-arm64.zip'
def sha(b):return hashlib.sha256(b).hexdigest()
def read(path,cap):
    p=Path(path);st=p.lstat();assert stat.S_ISREG(st.st_mode) and 0<=st.st_size<=cap
    with p.open('rb')as f:b=f.read(cap+1)
    assert len(b)==st.st_size<=cap
    return b
def rows(raw):return {n:h for h,n in (l.split(maxsplit=1) for l in raw.decode('ascii').splitlines())}
def main():
    ap=argparse.ArgumentParser()
    for n in ('stage','native-a','native-b','previous-core','fixture-a','fixture-b','scratch'):ap.add_argument('--'+n,type=Path,required=True)
    a=ap.parse_args();root=a.scratch.resolve();root.mkdir(parents=True,exist_ok=True)
    assert not root.is_relative_to(HERE.parents[1])
    assert a.fixture_a.name==a.fixture_b.name==NAME and not os.path.samefile(a.fixture_a,a.fixture_b)
    ra=read(a.fixture_a,32*1024*1024);rb=read(a.fixture_b,32*1024*1024);assert ra==rb and len(ra)<32*1024*1024 and ra[-22:-18]==b'PK\x05\x06' and struct.unpack_from('<H',ra,len(ra)-2)[0]==0
    old=read(a.previous_core,32*1024*1024);assert sha(old)==OLD
    na=read(a.native_a,4*1024*1024);nb=read(a.native_b,4*1024*1024);assert not os.path.samefile(a.native_a,a.native_b) and na==nb and len(na)==1873544 and sha(na)==NATIVE
    c=(P/'separate-source-331.sha256').read_bytes();m=(P/'source-331.modes').read_bytes();assert sha(c)==CLOSURE and sha(m)==MODES and c==(a.stage/'source-closure.sha256').read_bytes() and m==(a.stage/'source-modes.tsv').read_bytes()
    src=rows(c);modes={n:int(v,8)for n,v in rows(m).items()};assert set(src)==set(modes) and len(src)==331
    prefix='source/';np='lib/arm64-v8a/libvoxelpreview.so';tp='lib/arm64-v8a/libtyped_core.so';hp='include/typed_core.h'
    licenses=('licenses/Rust-COPYRIGHT-library.html','licenses/Rust-LICENSE-APACHE','licenses/Rust-LICENSE-MIT')
    order=['README.txt','manifest.json',np,tp]+[prefix+n for n in sorted(src)]+[hp]+list(licenses)
    assert len(order)==339
    with zipfile.ZipFile(a.fixture_a)as z,zipfile.ZipFile(a.previous_core)as oldz:
        assert z.namelist()==order and len(z.namelist())==len(set(z.namelist())) and sum(i.file_size for i in z.infolist())<=32*1024*1024 and all(i.file_size<=4*1024*1024 for i in z.infolist()) and z.testzip()is None and not z.comment
        expected={np:na,tp:oldz.read(tp),hp:oldz.read(hp)}
        assert sha(expected[tp])=='69b7ef51aed687e831d659a8806184628df84f5d398d0342a026c655d9dce14a'
        assert sha(expected[hp])=='b68cc62597b9c2b199eceb3d92e447d0e802658f2ed3e0831bb169bf9f1bd554'
        for n in licenses:expected[n]=oldz.read(n)
        for n,h in src.items():
            p=a.stage/n;b=read(p,1024*1024);assert sha(b)==h and stat.S_IMODE(p.stat().st_mode)==modes[n];expected[prefix+n]=b
        for n in ('README.txt','manifest.json'):expected[n]=z.read(n)
        manifest=json.loads(expected['manifest.json'])
        assert manifest['state']=='WIP_FIXTURE_NO_APK_OR_REVIEW' and manifest['application_id']=='io.opencore.voxelpreview.next' and manifest['version']=='0.25.0'
        assert manifest['native_source_count']==331 and manifest['native_executable_count']==44 and manifest['typed_dependency_count']==25 and manifest['preview_lib_sha256']==NATIVE and manifest['native_closure_sha256']==CLOSURE and manifest['native_modes_sha256']==MODES
        assert manifest['physical_install_tested']is False and manifest['data_migration']is False and manifest['upgrade_0_24']is False
        for key in ('apk_sha256','apk_bytes','apk_audit_sha256','review_sha256','reviewed_java_list_sha256','reviewed_source_manifest_sha256','reviewed_dex_sha256','reviewed_dex_bytes','reviewed_dex_classlist_sha256','apk_manifest_axml_sha256','apk_java_classes','apk_native_data_offset','signer_sha256','signer_public_key_sha256','source_commit','source_remote_commit','source_tree','source_remote_tree'):assert manifest[key]is None
        assert expected['README.txt'].startswith(b'WIP PRIVATE FIXTURE ONLY')
        with tempfile.TemporaryDirectory(prefix='independent-fixture-extract.',dir=root) as temp:
            dest=Path(temp);count=0;exec_count=0
            for i in z.infolist():
                n=i.filename;assert i.date_time==(1980,1,1,0,0,0) and i.create_system==3 and i.compress_type==zipfile.ZIP_DEFLATED and not i.extra and not i.comment
                assert not n.startswith('/') and all(x not in ('','.','..') for x in n.split('/')) and n==PurePosixPath(n).as_posix()
                mode=modes[n[len(prefix):]] if n.startswith(prefix) else 0o644
                assert i.external_attr>>16==(stat.S_IFREG|mode) and z.read(i)==expected[n]
                q=dest/n;q.parent.mkdir(parents=True,exist_ok=True)
                with q.open('xb')as f:f.write(z.read(i))
                q.chmod(mode)
                count+=1;exec_count+=mode==0o755
            seen={p.relative_to(dest).as_posix() for p in dest.rglob('*') if p.is_file()}
            assert seen==set(order) and count==339 and exec_count==44
            for n in order:
                q=dest/n;assert sha(read(q,4*1024*1024))==sha(expected[n])
                assert stat.S_IMODE(q.stat().st_mode)==(modes[n[len(prefix):]] if n.startswith(prefix)else 0o644)
        # Independent typed dependency set; original exact bytes unchanged.
        def typed(n):
            r=n.removeprefix('native-evaluation/')
            return (r.startswith(('typed-core-api/','section-world/','typed-section-mesh/')) and PurePosixPath(r).suffix in {'.rs','.c','.h','.toml','.lock','.sh'})or r=='mc-headless/rust-adapter/state_registry.rs'
        old_set={n[len(prefix):]for n in oldz.namelist()if n.startswith(prefix+'native-evaluation/')and typed(n[len(prefix):])}
        new_set={n for n in src if typed(n)};assert old_set==new_set and len(new_set)==25
        assert all(z.read(prefix+n)==oldz.read(prefix+n)for n in new_set)
    print(json.dumps({'status':'pass','scope':'independent_wip_only_not_release','fixture_bytes':len(ra),'fixture_sha256':sha(ra),'two_independent_outputs_equal':True,'entries':339,'source_entries':331,'executable_sources':44,'typed_dependencies':25,'exact_licenses_header_typed_native':True,'metadata_binding_null':True,'reextract_exact':True},sort_keys=True))
if __name__=='__main__':main()
