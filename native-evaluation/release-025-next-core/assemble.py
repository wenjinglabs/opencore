#!/usr/bin/env python3
"""Exact selected331 source-bound Next Core assembly, separate from APK gate.
No keys, signing, device install, update, upload, or network. Fixture is WIP.
"""
import argparse,hashlib,io,json,os,re,stat,struct,subprocess,sys,tempfile,zipfile
from pathlib import Path,PurePosixPath
HERE=Path(__file__).resolve().parent
REPO=HERE.parents[1];PREP=HERE.parent/'voxel-opt/release-025-native-preparation'
OLD_CORE='7cbdb3dc96cfecca995b4a9bf0ca22128b64045c1c6fa7879b01d2cf68ad9834'
OLD_NATIVE='8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1'
NATIVE='8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643';SIZE=1873544
TYPED='69b7ef51aed687e831d659a8806184628df84f5d398d0342a026c655d9dce14a'
HEADER='b68cc62597b9c2b199eceb3d92e447d0e802658f2ed3e0831bb169bf9f1bd554'
TYPED_COMMIT='0d9c9af8849346ea585ef0a0e67b8c7308a499a4'
PREP_MANIFEST='d6c60e866909a58cd93b79f4796ca797665a75b1338097a70d1e6cbc58bcec12'
OLD_CLOSURE='4e1f900db7da9288d8c85f6126b6aae4989a0b907776a5032751fa38de539ddd'
CLOSURE='5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d'
MODES='bd7d9076727a467a904d47ea322be18206241ad522cb1cb5fc989b10ff287ac8'
EXPORTS='5ce0482733ebdade87138e06a2cadc5814b3efe8ac39da990de0b16280f6ea0c'
LICENSES={'Rust-LICENSE-APACHE':'62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a',
          'Rust-LICENSE-MIT':'b71bd43a069ca0641a9ecfe585ca7b3c53b5cc1608f8b68321168698e28b5ea1',
          'Rust-COPYRIGHT-library.html':'0a65bb747c49c7bb816cbc7188319bd6e4e8d08091c1190b8a3c0971c47968ed'}
OLD_SIGNER='d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6'
OLD_PUBLIC_KEY='749493760be99398c90ac82ff500566bec755fe1d352c274c018a45fe3f653bc'
PREFIX='native-evaluation/';NP='lib/arm64-v8a/libvoxelpreview.so';TP='lib/arm64-v8a/libtyped_core.so';HP='include/typed_core.h'
PROJECT_LICENSE=PREFIX+'voxel-opt/native/LICENSE-OpenCore-Apache-2.0'
CORE_META={'README.txt','manifest.json',NP,TP,HP}|{'licenses/'+n for n in LICENSES}
APK_ENTRIES={'AndroidManifest.xml','resources.arsc','classes.dex',NP,'assets/license/LICENSE-OpenCore-Apache-2.0'}|{'assets/license/'+x for x in LICENSES}
PACKAGE='io.opencore.voxelpreview.next';VERSION='0.25.0'
APK_NAME='OpenCoreVoxelPreviewNext-0.25.0-arm64.apk'
FINAL_NAME='OpenCoreNativeCoreNext-0.25.0-arm64.zip'
FIXTURE_NAME='WIP-NOT-A-RELEASE-OpenCoreNativeCoreNext-0.25.0-arm64.zip'
REVIEW_KEYS={'schema_version','package','version','mode','source_manifest_sha256','java_list_sha256','dex_sha256','dex_bytes','dex_classlist_sha256','dex_class_count','native_sha256','native_closure_sha256','native_modes_sha256','native_exports_sha256','source_commit','source_tree'}
AUDIT_KEYS={'status','scope','package','version','apk_sha256','signer_sha256','min_api','target_api','permissions','activities','exported_activities','java_classes','jni_exports','native_sha256','native_data_offset','native_source_count','all_native_source_modes_verified','old_fallback_unchanged','data_migration','network','physical_install_tested'}|{'review_sha256','source_commit','source_tree','source_manifest_sha256','java_list_sha256','dex_sha256','dex_bytes','dex_classlist_sha256','native_closure_sha256','native_modes_sha256','native_exports_sha256','signer_public_key_sha256','next_manifest_axml_sha256'}
CAP_FILE=1024*1024;CAP_SOURCE=16*1024*1024;CAP_CORE=32*1024*1024;CAP_APK=16*1024*1024
TIME=(1980,1,1,0,0,0)
# Only obvious real-credential formats, in already exact pinned text.
# This supplements exact allowlisting, is NOT a comprehensive secret scanner.
SECRET=re.compile(rb'-----BEGIN (?:RSA |EC |OPENSSH |DSA |ENCRYPTED )?PRIVATE KEY-----|\bgh[pousr]_[A-Za-z0-9]{36,}\b|\bxox[baprs]-[A-Za-z0-9-]{20,}\b|\bAKIA[A-Z0-9]{16}\b|\bsk-(?:proj-|svcacct-)?[A-Za-z0-9_-]{40,}\b')

def require(ok,msg):
    if not ok:raise ValueError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def fullhash(x,n=64):return type(x) is str and re.fullmatch(r'[0-9a-f]{%d}'%n,x) is not None
def read(path,cap,allow_empty=False):
    # No symlink, FIFO, socket, device, or unbounded read. Hash the bytes
    # actually consumed, and reject changed size/metadata during reading.
    p=Path(path);fd=os.open(p,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK)
    try:
        st=os.fstat(fd);require(stat.S_ISREG(st.st_mode) and (0 if allow_empty else 1)<=st.st_size<=cap,'bounded regular input')
        with os.fdopen(fd,'rb',closefd=False) as f:b=f.read(cap+1)
        end=os.fstat(fd);require(len(b)==st.st_size<=cap and (st.st_dev,st.st_ino,st.st_size,st.st_mtime_ns,st.st_ctime_ns)==(end.st_dev,end.st_ino,end.st_size,end.st_mtime_ns,end.st_ctime_ns),'input changed while reading')
        return b
    finally:os.close(fd)
def pin(path,h,cap=CAP_FILE,allow_empty=False):
    require(fullhash(h),'SHA256 format');b=read(path,cap,allow_empty);require(sha(b)==h,'exact input pin mismatch: '+Path(path).name);return b
def noduplicates(pairs):
    d={}
    for k,v in pairs:
        require(k not in d,'duplicate JSON key');d[k]=v
    return d
def loads(b):
    return json.loads(b.decode('utf-8'),object_pairs_hook=noduplicates,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite JSON')))
def canonical(d):return (json.dumps(d,indent=2,sort_keys=True,ensure_ascii=True,allow_nan=False)+'\n').encode('utf-8')
def safe_name(n):
    return type(n)is str and len(n)<=512 and n==PurePosixPath(n).as_posix() and not n.startswith('/') and '\\' not in n and all(x not in ('','.','..') for x in n.split('/')) and not any(ord(c)<32 or ord(c)==127 for c in n)
def rows(b,prefix=PREFIX):
    result={}
    for line in b.decode('ascii').splitlines():
        m=re.fullmatch(r'([0-9a-f]{64})  (.+)',line)
        require(m is not None,'source manifest row');d,n=m.groups()
        require(safe_name(n) and n.startswith(prefix) and n not in result,'source manifest path');result[n]=d
    return result
def mode_rows(b):
    result={}
    for line in b.decode('ascii').splitlines():
        m=re.fullmatch(r'(644|755)  (.+)',line)
        require(m is not None,'mode manifest row');v,n=m.groups()
        require(safe_name(n)and n.startswith(PREFIX)and n not in result,'mode path');result[n]=int(v,8)
    return result
def all_expected_dirs(files):
    return {str(parent) for n in files for parent in PurePosixPath(n).parents if str(parent)!='.'}
def closed_tree(root,expected):
    p=Path(root);require(p.is_dir() and not p.is_symlink(),'closed source stage')
    files=set();dirs=set()
    for base,subdirs,fnames in os.walk(p,followlinks=False):
        for n in subdirs:
            q=Path(base)/n;require(stat.S_ISDIR(q.lstat().st_mode) and not q.is_symlink(),'source directory is not regular')
            dirs.add(q.relative_to(p).as_posix())
        for n in fnames:
            q=Path(base)/n;require(stat.S_ISREG(q.lstat().st_mode) and not q.is_symlink(),'source file is not regular')
            files.add(q.relative_to(p).as_posix())
    require(files==set(expected) and dirs==all_expected_dirs(expected),'exact closed source file/directory set')
def source_text(b,n):
    require(b'\0'not in b and not SECRET.search(b),'nontext/obvious credential in exact source: '+n)
    b.decode('utf8')
def pins():
    # Selected exact reviewed result manifests, not recursive project scan.
    pin(PREP/'results/SHA256SUMS',PREP_MANIFEST,131072)
    old=rows(pin(PREP/'results/old-native-272.sha256',OLD_CLOSURE,131072))
    raw=pin(PREP/'results/separate-source-331.sha256',CLOSURE,131072);new=rows(raw)
    mr=pin(PREP/'results/source-331.modes',MODES,131072);m=mode_rows(mr)
    exp=pin(PREP/'results/exports126.txt',EXPORTS,32768)
    require(len(old)==272 and len(new)==331 and set(old)<set(new)==set(m) and len(new.keys()-old.keys())==59,'exact old/new source sets')
    require(sum(x==0o755 for x in m.values())==44,'exact source executable count')
    require({n for n in old if old[n]!=new[n]}=={PREFIX+'voxel-opt/native/build.sh',PREFIX+'voxel-opt/native/exports.map'},'only staged builder/map changes')
    require(len(exp.decode().splitlines())==126 and len(set(exp.decode().splitlines()))==126,'exact scoped exports')
    return old,new,m,raw,mr,exp
def load_stage(stage,context):
    old,new,m,raw,mr,exp=context;p=Path(stage)
    require(p.is_dir()and not p.is_symlink(),'stage regular directory')
    require(pin(p/'source-closure.sha256',CLOSURE,131072)==raw and pin(p/'source-modes.tsv',MODES,131072)==mr and pin(p/'exports126.txt',EXPORTS,32768)==exp,'exact generated stage records')
    # The stage's auxiliary records are never archived. Reject extras
    # under native source; exact path prefix stripped only for tree walk.
    closed_tree(p/'native-evaluation',{n[len(PREFIX):] for n in new})
    leaves={};total=0
    for n,h in new.items():
        path=p/n;b=pin(path,h,CAP_FILE,True)
        require(stat.S_IMODE(path.lstat().st_mode)==m[n],'exact source mode: '+n)
        source_text(b,n);total+=len(b);require(total<=CAP_SOURCE,'source total cap');leaves[n]=b
    return leaves
def zip_open(raw,expected,cap):
    z=zipfile.ZipFile(io.BytesIO(raw));infos=z.infolist()
    require(len(infos)==len(expected) and {i.filename for i in infos}==set(expected) and len({i.filename for i in infos})==len(infos),'exact ZIP member set, no duplicate/extra')
    require(sum(i.file_size for i in infos)<=cap and all(i.file_size<=cap and safe_name(i.filename) and i.orig_filename==i.filename and not i.is_dir() and not (i.flag_bits&1) and i.compress_type in (0,8) and stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) for i in infos),'bounded regular unencrypted ZIP members')
    require(z.testzip() is None,'ZIP CRC')
    return z
def typed_dep(n):
    rel=n[len(PREFIX):]
    return n.startswith(PREFIX) and ((rel.startswith(('typed-core-api/','section-world/','typed-section-mesh/')) and PurePosixPath(rel).suffix in {'.rs','.c','.h','.toml','.lock','.sh'}) or rel=='mc-headless/rust-adapter/state_registry.rs')
def prior_inputs(previous,context,leaves):
    old,new,m,_,_,_=context;raw=pin(previous,OLD_CORE,CAP_CORE)
    with zip_open(raw,CORE_META|{'source/'+n for n in old},CAP_CORE) as z:
        manifest=loads(z.read('manifest.json'))
        require(manifest['version']=='0.24.0' and manifest['preview_lib_sha256']==OLD_NATIVE and manifest['typed_core_lib_sha256']==TYPED and manifest['typed_core_remote_commit']==TYPED_COMMIT and manifest['android_min_api']==29 and manifest['abi']=='arm64-v8a' and manifest['physical_install_tested'] is False,'exact prior ABI metadata')
        require(sha(z.read(NP))==OLD_NATIVE,'exact old native')
        # Verify all old source hashes/permissions, not just the typed subset.
        for n,h in old.items():
            i=z.getinfo('source/'+n);require(sha(z.read(i))==h and i.external_attr>>16==(stat.S_IFREG|m[n]),'old source bytes/modes: '+n)
        a={n for n in old if typed_dep(n)};b={n for n in new if typed_dep(n)}
        require(a==b and bool(a),'typed ABI dependency set changed; rebuild required')
        for n in a:require(z.read('source/'+n)==leaves[n],'typed ABI dependency changed; rebuild required')
        typed=z.read(TP);header=z.read(HP);require(sha(typed)==TYPED and sha(header)==HEADER and header==leaves[PREFIX+'typed-core-api/typed_core.h'],'exact prior typed library/header')
        licenses={}
        for n,h in LICENSES.items():
            q=z.read('licenses/'+n);require(sha(q)==h,'prior license changed');licenses[n]=q
    return typed,header,licenses,len(a)
def link_bytes(a,b):
    require(Path(a).resolve()!=Path(b).resolve() and not os.path.samefile(a,b),'distinct A/B independent artifact inputs')
    x=pin(a,NATIVE,4*CAP_FILE);y=pin(b,NATIVE,4*CAP_FILE)
    require(len(x)==SIZE and x==y,'exact selected A/B native bytes')
    return x
def approved_review(raw):
    d=loads(raw);require(type(d)is dict and set(d)==REVIEW_KEYS and type(d['schema_version'])is int and d['schema_version']==1 and d['package']==PACKAGE and d['version']==VERSION and d['mode']=='separate_next_test','exact Next review shape')
    for k in REVIEW_KEYS-{'schema_version','package','version','mode','dex_bytes','dex_class_count','source_commit','source_tree'}:require(fullhash(d[k]),'review hash '+k)
    require(d['native_sha256']==NATIVE and d['native_closure_sha256']==CLOSURE and d['native_modes_sha256']==MODES and d['native_exports_sha256']==EXPORTS,'review selects different native')
    require(fullhash(d['source_commit'],40)and fullhash(d['source_tree'],40),'review exact source commit/tree')
    require(type(d['dex_bytes'])is int and 112<=d['dex_bytes']<=4*CAP_FILE and type(d['dex_class_count'])is int and 642<d['dex_class_count']<=1024,'bounded reviewed DEX')
    return d
def approved_audit(raw,review,apksha,reviewsha,public_key):
    d=loads(raw);require(type(d)is dict and set(d)==AUDIT_KEYS,'exact signed Next audit shape')
    expect={'status':'ok','scope':'distinct_next_test_not_upgrade_not_phone','package':PACKAGE,'version':VERSION,'apk_sha256':apksha,'min_api':29,'target_api':35,'permissions':0,'activities':9,'exported_activities':1,'java_classes':review['dex_class_count'],'jni_exports':126,'native_sha256':NATIVE,'native_source_count':331,'all_native_source_modes_verified':True,'old_fallback_unchanged':True,'data_migration':False,'network':False,'physical_install_tested':False}
    require(fullhash(reviewsha) and fullhash(public_key) and public_key!=OLD_PUBLIC_KEY,'review/public-key binding')
    expect.update({'review_sha256':reviewsha,'source_commit':review['source_commit'],'source_tree':review['source_tree'],
        'source_manifest_sha256':review['source_manifest_sha256'],'java_list_sha256':review['java_list_sha256'],
        'dex_sha256':review['dex_sha256'],'dex_bytes':review['dex_bytes'],'dex_classlist_sha256':review['dex_classlist_sha256'],
        'native_closure_sha256':CLOSURE,'native_modes_sha256':MODES,'native_exports_sha256':EXPORTS,'signer_public_key_sha256':public_key})
    require(fullhash(d['next_manifest_axml_sha256']),'exact signed binary manifest hash')
    require(all(type(d[k])is type(v) and d[k]==v for k,v in expect.items()),'signed audit exact reviewed scope')
    require(fullhash(d['signer_sha256'])and d['signer_sha256']!=OLD_SIGNER,'distinct public next test signer')
    require(type(d['native_data_offset'])is int and 0<d['native_data_offset']<CAP_APK and d['native_data_offset']%16384==0,'signed native alignment')
    return d
def run(argv,cap=4*CAP_FILE,timeout=120):
    r=subprocess.run([str(x)for x in argv],stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout,check=True)
    require(len(r.stdout)<=cap and len(r.stderr)<=cap,'bounded command output')
    return r.stdout
def git(repo,*args):
    return run(['git','-C',repo,*args],cap=8*CAP_FILE)
def commit_inputs(repo,review,java_list,new,m,leaves,remote_commit,remote_tree):
    require(fullhash(remote_commit,40)and fullhash(remote_tree,40) and remote_tree==review['source_tree'],'externally verified remote commit/tree format and match')
    commit=review['source_commit'];require(git(repo,'rev-parse',commit+'^{tree}').decode().strip()==review['source_tree'],'local exact reviewed source tree')
    # Content and modes of committed native inputs and Java review list
    # must match exactly; no worktree/submodule/symlink reads.
    java=rows(java_list,'io/opencore/voxelpreview/')
    require(sha(java_list)==review['java_list_sha256'] and len(java)==87 and all(re.fullmatch(r'io/opencore/voxelpreview/[A-Za-z0-9]+\.java',n) for n in java),'exact reviewed Java87 list')
    java_prefix=PREFIX+'voxel-opt/android/src/'
    manifest_path=PREFIX+'voxel-opt/android/AndroidManifest.xml'
    expect={n:(h,m[n],len(leaves[n])) for n,h in new.items()}
    expect.update({java_prefix+n:(h,0o644,None) for n,h in java.items()})
    expect[manifest_path]=(review['source_manifest_sha256'],0o644,None)
    records={};observed_java=set()
    for row in git(repo,'ls-tree','-r','-z',commit,'--',PREFIX.rstrip('/')).split(b'\0'):
        if not row:continue
        meta,name=row.split(b'\t',1);mode,kind,oid=meta.split();n=name.decode('utf8')
        if n.startswith(java_prefix):observed_java.add(n)
        if n not in expect:continue
        require(n not in records and kind==b'blob' and mode.decode()=='100%03o'%expect[n][1] and fullhash(oid.decode(),40),'exact committed source entry: '+n)
        records[n]=oid.decode()
    require(set(records)==set(expect) and observed_java=={java_prefix+n for n in java},'exact committed native and closed Java source sets')
    # Batch reads only explicitly pinned blobs. Check size before reading.
    proc=subprocess.Popen(['git','-C',str(repo),'cat-file','--batch'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL)
    try:
        for n,(h,_,sz) in sorted(expect.items()):
            oid=records[n];proc.stdin.write((oid+'\n').encode());proc.stdin.flush()
            line=proc.stdout.readline(256).decode('ascii').strip().split()
            require(len(line)==3 and line[0]==oid and line[1]=='blob' and line[2].isdecimal(),'committed blob header')
            size=int(line[2]);require(0<=size<=CAP_FILE and (sz is None or size==sz),'committed blob bound')
            b=proc.stdout.read(size);require(len(b)==size and proc.stdout.read(1)==b'\n'and sha(b)==h,'exact committed bytes: '+n)
        proc.stdin.close();require(proc.wait(timeout=120)==0,'git batch exit')
    finally:
        if proc.poll() is None:proc.kill();proc.wait()
    return commit,review['source_tree']
def apk_inputs(args,review,audit,native,licenses,leaves):
    p=Path(args.apk);require(p.name==APK_NAME and fullhash(args.apk_sha),'exact reviewed signed Next artifact name/hash')
    require(fullhash(args.public_key) and args.public_key!=OLD_PUBLIC_KEY,'distinct approved Next public key digest')
    raw=pin(p,args.apk_sha,CAP_APK)
    with zip_open(raw,APK_ENTRIES,32*CAP_FILE) as z:
        require(z.read(NP)==native and z.getinfo(NP).compress_type==zipfile.ZIP_STORED,'exact selected stored native in signed APK')
        dex=z.read('classes.dex');require(len(dex)==review['dex_bytes'] and sha(dex)==review['dex_sha256'],'exact reviewed DEX')
        require(sha(z.read('AndroidManifest.xml'))==audit['next_manifest_axml_sha256'],'exact audited Next binary manifest bytes')
        for n,b in licenses.items():require(z.read('assets/license/'+n)==b,'exact signed Rust license')
        require(z.read('assets/license/LICENSE-OpenCore-Apache-2.0')==leaves[PROJECT_LICENSE],'exact signed project license')
        off=z.getinfo(NP).header_offset;require(0<=off<=len(raw)-30 and raw[off:off+4]==b'PK\x03\x04','native local ZIP header')
        namesize,extrasize=struct.unpack_from('<HH',raw,off+26);offset=off+30+namesize+extrasize
        require(offset==audit['native_data_offset'] and offset%16384==0 and raw[offset:offset+len(native)]==native,'exact signed native data offset/bytes')
    # Repeat read-only official public APK signature, alignment, package,
    # and permission checks; no signer secrets required by assembler.
    tools=Path(args.tools);verify=run([tools/'apksigner','verify','--verbose','--print-certs',p]).decode()
    require('Number of signers: 1'in verify.splitlines() and 'Verified using v3 scheme (APK Signature Scheme v3): true'in verify.splitlines() and re.findall(r'^Signer #1 certificate SHA-256 digest: ([0-9a-f]{64})$',verify,re.M)==[audit['signer_sha256']] and re.findall(r'^Signer #1 public key SHA-256 digest: ([0-9a-f]{64})$',verify,re.M)==[args.public_key],'actual exact public Next signature and new key')
    run([tools/'zipalign','-c','-P','16','4',p])
    require(run([tools/'aapt2','dump','permissions',p]).decode().strip()=='package: '+PACKAGE,'actual no permissions in separate app')
    badging=run([tools/'aapt2','dump','badging',p]).decode()
    require(re.search(r"(?m)^package: name='"+re.escape(PACKAGE)+r"' versionCode='25' versionName='0\.25\.0'(?: |$)",badging) is not None,'actual Next package version')
    require(pin(p,args.apk_sha,CAP_APK)==raw,'signed APK changed during read-only verification')
    return len(raw)
def base_manifest(typed_count,fixture,binding):
    return {'schema_version':2,'version':VERSION,'application_id':PACKAGE,'release_channel':'next_test_side_by_side',
            'state':'WIP_FIXTURE_NO_APK_OR_REVIEW' if fixture else 'review_bound_next_test',
            'abi':'arm64-v8a','android_min_api':29,'preview_lib_sha256':NATIVE,'preview_lib_bytes':SIZE,
            'native_rebuild_sha256':NATIVE,'native_archive_layout':'separate','jni_exports':126,
            'native_source_count':331,'native_closure_sha256':CLOSURE,'native_modes_sha256':MODES,'native_exports_sha256':EXPORTS,'native_executable_count':44,'native_preparation_manifest_sha256':PREP_MANIFEST,
            'previous_core_sha256':OLD_CORE,'typed_core_lib_sha256':TYPED,'typed_core_header_sha256':HEADER,'typed_core_remote_commit':TYPED_COMMIT,'typed_dependency_count':typed_count,
            'physical_install_tested':False,'data_migration':False,'upgrade_0_24':False,
            'repository':'https://github.com/wenjinglabs/opencore/tree/feature/rust-native-evaluation',
            'scope':'Original Rust engine native companion; separate typed-control C ABI, not second active game engine. Distinct Next test app, not 0.24 upgrade or Minecraft Java/modpack compatibility/physical ARM performance.',
            **binding}
def payload(args,fixture):
    c=pins();leaves=load_stage(args.stage,c);native=link_bytes(args.native_a,args.native_b)
    typed,header,licenses,typed_count=prior_inputs(args.previous_core,c,leaves)
    if fixture:
        binding={'apk_sha256':None,'apk_bytes':None,'apk_audit_sha256':None,'review_sha256':None,'reviewed_java_list_sha256':None,'reviewed_source_manifest_sha256':None,'reviewed_dex_sha256':None,'reviewed_dex_bytes':None,'reviewed_dex_classlist_sha256':None,'apk_manifest_axml_sha256':None,'apk_java_classes':None,'apk_native_data_offset':None,'signer_sha256':None,'signer_public_key_sha256':None,'source_commit':None,'source_remote_commit':None,'source_tree':None,'source_remote_tree':None}
    else:
        rr=pin(args.review,args.review_sha,8192);r=approved_review(rr)
        ar=pin(args.audit,args.audit_sha,8192);a=approved_audit(ar,r,args.apk_sha,args.review_sha,args.public_key)
        jl=pin(args.java_list,r['java_list_sha256'],65536)
        commit,tree=commit_inputs(args.repo,r,jl,c[1],c[2],leaves,args.remote_commit,args.remote_tree)
        apk_size=apk_inputs(args,r,a,native,licenses,leaves)
        binding={'apk_sha256':args.apk_sha,'apk_bytes':apk_size,'apk_audit_sha256':args.audit_sha,'review_sha256':args.review_sha,'reviewed_java_list_sha256':r['java_list_sha256'],'reviewed_source_manifest_sha256':r['source_manifest_sha256'],'reviewed_dex_sha256':r['dex_sha256'],'reviewed_dex_bytes':r['dex_bytes'],'reviewed_dex_classlist_sha256':r['dex_classlist_sha256'],'apk_manifest_axml_sha256':a['next_manifest_axml_sha256'],'apk_java_classes':a['java_classes'],'apk_native_data_offset':a['native_data_offset'],'signer_sha256':a['signer_sha256'],'signer_public_key_sha256':args.public_key,'source_commit':commit,'source_remote_commit':args.remote_commit,'source_tree':tree,'source_remote_tree':args.remote_tree}
    manifest=base_manifest(typed_count,fixture,binding)
    text=('WIP PRIVATE FIXTURE ONLY — NOT A RELEASE. No signed APK, source review or remote source binding.\n' if fixture else 'OpenCore Native Core Next 0.25.0; companion to separately signed io.opencore.voxelpreview.next test APK, not an upgrade of 0.24.\n')
    text+='Android ARM64 API29+. One original Rust engine preview JNI and separate reusable typed-control ABI.\nExact pinned native sources and licenses; no worlds, keys or private data in this allowlisted archive.\nNo physical device install, FPS, memory, power or Minecraft Java/modpack compatibility claim. See manifest.json.\n'
    data={'README.txt':(text.encode(),0o644),'manifest.json':(canonical(manifest),0o644),NP:(native,0o644),TP:(typed,0o644)}
    for n in sorted(leaves):data['source/'+n]=(leaves[n],c[2][n])
    data[HP]=(header,0o644)
    for n in sorted(licenses):data['licenses/'+n]=(licenses[n],0o644)
    require(len(data)==339 and sum(len(b)for b,_ in data.values())<=CAP_CORE,'exact bundle count/cap')
    return data,manifest
def deterministic_write(z,data):
    for name,(b,mode) in data.items():
        i=zipfile.ZipInfo(name,TIME);i.create_system=3;i.external_attr=(stat.S_IFREG|mode)<<16;i.compress_type=zipfile.ZIP_DEFLATED;i.extra=b'';i.comment=b''
        z.writestr(i,b,compress_type=zipfile.ZIP_DEFLATED,compresslevel=9)
def canonical_archive(data):
    out=io.BytesIO()
    with zipfile.ZipFile(out,'w',allowZip64=False) as z:deterministic_write(z,data)
    b=out.getvalue();require(len(b)<=CAP_CORE,'canonical archive cap');return b
def verify_data(raw,data,external):
    # Re-serialize from the exact allowlist to reject an otherwise readable
    # ZIP with trailing bytes, hidden local-header/central data, different
    # compression encoding, or noncanonical extra metadata. The separate
    # regular-file extraction below then checks all actual decoded leaves.
    require(raw==canonical_archive(data),'noncanonical ZIP bytes or trailing data')
    with zip_open(raw,data,CAP_CORE) as z:
        infos=z.infolist();require([i.filename for i in infos]==list(data)and z.comment==b'','deterministic ZIP order/comment')
        root=Path(external)
        for i in infos:
            b,mode=data[i.filename];require(i.date_time==TIME and i.create_system==3 and i.external_attr>>16==(stat.S_IFREG|mode)and i.extra==b''and i.comment==b''and i.compress_type==zipfile.ZIP_DEFLATED,'exact ZIP metadata')
            # Manual bounded regular extraction, not extractall.
            p=root/i.filename;p.parent.mkdir(parents=True,exist_ok=True);q=z.read(i)
            require(len(q)==len(b)and sha(q)==sha(b),'exact ZIP member bytes')
            with p.open('xb') as f:f.write(q)
            p.chmod(mode)
        closed_tree(root,set(data))
        # Re-read from independent extracted files and compare bytes/modes.
        for name,(b,mode) in data.items():
            p=root/name;require(read(p,CAP_CORE,True)==b and stat.S_IMODE(p.stat().st_mode)==mode,'independent re-extract mismatch')
        require(len(loads((root/'manifest.json').read_bytes()))>0,'extracted manifest')
    return sha(raw)
def verify_archive(path,expected,fixture):
    p=Path(path);require(p.name==(FIXTURE_NAME if fixture else FINAL_NAME) and not p.resolve().is_relative_to(REPO.resolve()),'distinct exact artifact name, external scratch')
    raw=read(p,CAP_CORE)
    with tempfile.TemporaryDirectory(prefix='core-reextract.',dir=p.resolve().parent) as r:return verify_data(raw,expected,r)
def assemble(path,data,fixture):
    p=Path(path);require(p.name==(FIXTURE_NAME if fixture else FINAL_NAME),'distinct exact artifact name')
    require(not os.path.lexists(p) and p.parent.is_dir() and not p.parent.resolve().is_relative_to(REPO.resolve()),'new output only external scratch, no overwrite')
    fd,tmpname=tempfile.mkstemp(prefix=p.name+'.',suffix='.tmp',dir=p.parent);os.close(fd);tmp=Path(tmpname)
    try:
        with zipfile.ZipFile(tmp,'w',allowZip64=False) as z:deterministic_write(z,data)
        raw=read(tmp,CAP_CORE)
        with tempfile.TemporaryDirectory(prefix='core-reextract.',dir=p.parent) as r:verify_data(raw,data,r)
        os.link(tmp,p);tmp.unlink()
        require(read(p,CAP_CORE)==raw,'output differs')
    finally:
        if tmp.exists():tmp.unlink()
    return sha(raw),len(raw)
def main(argv=None):
    ap=argparse.ArgumentParser(description=__doc__);sub=ap.add_subparsers(dest='command',required=True)
    for name in ('fixture','verify-fixture','assemble-reviewed-next','verify-reviewed-next'):
        p=sub.add_parser(name)
        for n in ('stage','native-a','native-b','previous-core'):p.add_argument('--'+n,type=Path,required=True)
        p.add_argument('--bundle' if name.startswith('verify') else '--out',type=Path,required=True)
        if 'reviewed-next'in name:
            for n in ('apk','audit','review','java-list','repo','tools'):p.add_argument('--'+n,type=Path,required=True)
            for n in ('apk-sha','audit-sha','review-sha','public-key','remote-commit','remote-tree'):p.add_argument('--'+n,required=True)
            if name=='assemble-reviewed-next':p.add_argument('--explicit-reviewed-next-assembly',action='store_true')
    a=ap.parse_args(argv);fixture='fixture'in a.command;verify=a.command.startswith('verify')
    try:
        if not fixture and not verify:require(a.explicit_reviewed_next_assembly,'explicit reviewed Next assembly switch required (not an approval generator)')
        if not fixture:require(not (a.bundle if verify else a.out).resolve().is_relative_to(a.repo.resolve()),'artifact external to exact reviewed repository')
        data,m=payload(a,fixture)
        if verify:dig=verify_archive(a.bundle,data,fixture);size=a.bundle.stat().st_size;name=a.bundle.name
        else:dig,size=assemble(a.out,data,fixture);name=a.out.name
        print(json.dumps({'status':'ok','state':m['state'],'artifact_name':name,'bytes':size,'sha256':dig,'source_count':331,'executable_source_count':44,'entries':339,'typed_dependency_count':m['typed_dependency_count'],'exact_independent_reextract':True,'physical_install_tested':False},sort_keys=True))
    except (ValueError,KeyError,TypeError,OSError,RuntimeError,UnicodeError,struct.error,zipfile.BadZipFile,subprocess.SubprocessError)as e:
        print('Core gate rejected: '+type(e).__name__+': '+str(e),file=sys.stderr);return 2
    return 0
if __name__=='__main__':sys.exit(main())
