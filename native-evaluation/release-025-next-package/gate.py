#!/usr/bin/env python3
"""Source-only, fail-closed side-by-side .25 test preparation and future read-only
artifact verification. Never signs, generates keys, installs, publishes or
migrates data. Final reviewed UI/D8/source pin record intentionally absent.
"""
import argparse,copy,hashlib,importlib.util,json,os,re,stat,struct,subprocess,sys,tempfile,xml.etree.ElementTree as ET,zipfile
from pathlib import Path
HERE=Path(__file__).resolve().parent;N=HERE.parent
P=N/'release-021-independent-audit/audit.py'
if hashlib.sha256(P.read_bytes()).hexdigest()!='b602102f87cb66d1fc38374c13ad9642c1ce22af7ed386a3f1f4eaba278168cf':raise RuntimeError('pinned prior independent parser differs')
sp=importlib.util.spec_from_file_location('prior_parser',P);p=importlib.util.module_from_spec(sp);sp.loader.exec_module(p)
req,sha=p.req,p.sha;A=p.ANDROID;X='{'+A+'}';OLD=p.APP;NEXT=OLD+'.next';LABEL='OpenCore Voxel Preview Next (Test)';FINITE='FiniteScene3DManualActivity'
OLDAPK='094d43352c5c072d3221261594df71136cb8f6138b35a1a997a087c6e439ae36';OLDCORE='7cbdb3dc96cfecca995b4a9bf0ca22128b64045c1c6fa7879b01d2cf68ad9834'
OLDMAN='6114c0c7247b639a8426bd9bad7163aca010b5ef66519fc0e69c38bc2c66af12';OLDDEX='c1c71dc422af6fb27340643749abe42c91f859ba82e3bf020e80318e14e5f638';OLDNATIVE='8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1'
OLDSOURCES='58aedcd2ff874e17eeb883a766ab1b6d57a6e31dd1bf2249572552625ad73bb7'
# Provisional exact separate candidate, never auto switch to common or later
# engine build. Final reviewer/parent may explicitly revise these constants.
NATIVE='8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643';NATIVE_SIZE=1873544
CLOSURE='5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d';MODES='bd7d9076727a467a904d47ea322be18206241ad522cb1cb5fc989b10ff287ac8';EXPORTS='5ce0482733ebdade87138e06a2cadc5814b3efe8ac39da990de0b16280f6ea0c'
BINDER='1a5481682c4e27a67c75094f08efd352b0560e9f2d3b36602928bc63c83e558e'
PREFIX='Java_io_opencore_voxelpreview_FiniteScene3DPreview_nativeFinite3D'
METHODS={
'Open':'(Landroid/content/Context;ZIIIIFFFI)J','RendererCreate':'(JJII)I','DefaultAcquire':'(JJII)J','Control':'(JJJJJIFFFFF)I','Craft':'(JJJJJJIJJJJ)I',
'BeginShift':'(JJJJJIII)J','BeginTeleport':'(JJJJJIIIFFF)J','Stage':'(JJJI)I','Commit':'(JJJI)I','Cancel':'(JJJ)I','TeleportCurrent':'(JJJJJFFF)I','Draw':'(JJJJJJ)I','PresentDefault':'(JJJJJJJJJ)I','Edit':'(JJJJJJIJJJJI)I','Save':'(JJJJJ[B)I','Reconcile':'(JJJJJ)I','Reset':'(JJ)I','DefaultRetire':'(JJJ)I','Release':'(JJ)I','ContextLost':'(JJ)I','Close':'(JJJJ)I','PrepareDiscard':'(JJJJ)J','ConfirmDiscard':'(JJZ)I','PrepareCloseRecovery':'(JJJJJ)J','ConfirmCloseRecovery':'(JJZ)I','Info':'(J)[J'}
NEW_NATIVE={PREFIX+k:v for k,v in METHODS.items()}
FINITE_ROOTS={'FiniteScene3D'+n for n in ('Info','ActionProof','Route','Execution','JniCalls','CpuPort','OwnerPort','ManualSession','EntryHandoff','Preview','ManualActivity','Form','ManualIntent')}
OLD_INGRESS={'src/schema.mjs':'6745e999e62511ddfec046bf3f1deb8d35c270b85d19853f2624b9577fd48cb1','src/worker.mjs':'c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc','migrations/0001_native_preview.sql':'91980b1815290c4ac585e70fdecacd3d398b72f4fb1b3709bb6210cb9cad26f3'}
def read(path,cap=1024*1024):
 path=Path(path);st=path.lstat();req(stat.S_ISREG(st.st_mode)and 0<st.st_size<=cap,'bounded regular closed input');b=path.read_bytes();req(len(b)==st.st_size,'input changed');return b
def pin(path,h,cap=1024*1024):b=read(path,cap);req(sha(b)==h,'exact input pin: '+Path(path).name);return b
def exact(a,b):
 if type(a)is not type(b):return False
 if isinstance(a,dict):return set(a)==set(b)and all(exact(a[k],b[k])for k in a)
 if isinstance(a,(tuple,list)):return len(a)==len(b)and all(exact(x,y)for x,y in zip(a,b))
 return a==b
def old_archive(apk,core=None,tools=None):
 raw,z=p.zipcheck(apk,16*1024*1024,1794663);req(sha(raw)==OLDAPK and set(z.namelist())==p.APK_SET,'exact .24 fallback APK')
 d=p.dex(z.read('classes.dex'));e=p.elf(z.read(p.NATIVE));req(len(d['classes'])==642 and len(d['native'])==100 and e['exports']==set(d['native'])and sha(z.read('classes.dex'))==OLDDEX and sha(z.read(p.NATIVE))==OLDNATIVE,'exact old642 and100 native')
 if tools:
  p.signature_and_alignment(apk,tools);req(sha(read(apk,16*1024*1024))==OLDAPK,'prior fallback recheck')
 if core:
  c,cz=p.zipcheck(core,32*1024*1024,1630942);req(sha(c)==OLDCORE and len(cz.namelist())==280 and cz.read(p.NATIVE)==z.read(p.NATIVE),'exact .24 fallback Core');req(sha(cz.read(p.TYPED))==p.OLD_TYPED,'prior typed24')
 else:cz=None
 return z,cz,d,e
def xml(raw):
 req(len(raw)<=16384 and b'<!'not in raw,'bounded plain source XML, no DTD/comment/entity')
 r=ET.fromstring(raw);return r
def source_node(x):
 req(not x.text or not x.text.strip(),'no XML text payload')
 req(not x.tail or not x.tail.strip(),'no XML tail payload')
 return (x.tag,dict(x.attrib),[source_node(c)for c in x])
def expected_source(old,next_id=False):
 root=xml(old);req(root.tag=='manifest'and root.get('package')==OLD and root.get(X+'versionCode')=='24'and root.get(X+'versionName')=='0.24.0','prior source manifest')
 app=root.find('application');req(app is not None and len(app)==8,'prior eight Activities')
 root.set(X+'versionCode','25');root.set(X+'versionName','0.25.0')
 prev=next(x for x in app if x.get(X+'name')=='.EditableScene3DManualActivity');new=copy.deepcopy(prev);new.set(X+'name','.'+FINITE);app.append(new)
 if next_id:
  root.set('package',NEXT);app.set(X+'label',LABEL)
  for node in [app]+list(app):
   name=node.get(X+'name');req(name is not None and name.startswith('.'),'expected reviewed component class');node.set(X+'name',OLD+name)
 return root
def source_manifest(old,candidate):
 req(sha(old)==OLDMAN,'exact prior .24 source manifest')
 wanted=expected_source(old)
 req(exact(source_node(xml(candidate)),source_node(wanted)),'candidate original package manifest must be exact 25/add-one internal Activity')
 return xml(candidate)
def next_manifest(old,candidate):
 source_manifest(old,candidate);r=expected_source(old,True)
 ET.register_namespace('android',A);ET.indent(r,space='    ')
 return ET.tostring(r,encoding='utf-8',xml_declaration=True)+b'\n'
def axml_expected(before):
 root=copy.deepcopy(before);req(root[0]==(None,'manifest')and root[1][(None,'package')]==OLD and root[1][(A,'versionCode')]==24 and root[1][(A,'versionName')]=='0.24.0','exact prior binary manifest')
 root[1][(None,'package')]=NEXT;root[1][(A,'versionCode')]=25;root[1][(A,'versionName')]='0.25.0'
 app=[x for x in root[2]if x[0]==(None,'application')];req(len(app)==1 and len(app[0][2])==8,'old eight activities');app=app[0]
 app[1][(A,'label')]=LABEL
 old=next(x for x in app[2]if x[1][(A,'name')]=='.EditableScene3DManualActivity');new=copy.deepcopy(old);new[1][(A,'name')]='.'+FINITE;app[2].append(new)
 for node in [app]+app[2]:node[1][(A,'name')]=OLD+node[1][(A,'name')]
 return root
def binary_manifest(old,cur):
 req(exact(axml_expected(p.axml(old)),p.axml(cur)),'full typed AXML next package/version/label/qualified classes/one internal Activity only')
 return 9
def ingress():
 for rel,h in OLD_INGRESS.items():pin(N/'native-preview-telemetry'/rel,h,512*1024)
def closure(stage,prior_core):
 req(stage.is_dir()and not stage.is_symlink()and (stage/'native-evaluation').is_dir()and not (stage/'native-evaluation').is_symlink(),'closed native stage directory')
 raw=pin(stage/'source-closure.sha256',CLOSURE,131072)
 rows=raw.decode('ascii').splitlines();req(len(rows)==331,'exact331 source records')
 paths={}
 for line in rows:
  m=re.fullmatch(r'([0-9a-f]{64})  (native-evaluation/[A-Za-z0-9._/-]+)',line);req(m is not None,'closure canonical path')
  h,name=m.groups();req(name not in paths and not any(x in ('','.','..')for x in name.split('/')),'closure path unique and safe');paths[name]=h
 req(list(paths)==sorted(paths),'canonical path-ordered source closure')
 mode_rows=pin(stage/'source-modes.tsv',MODES,65536).decode('ascii').splitlines();modes={}
 for line in mode_rows:
  m=re.fullmatch(r'(644|755)  (native-evaluation/[A-Za-z0-9._/-]+)',line);req(m is not None and m[2] not in modes,'canonical source mode row');modes[m[2]]=int(m[1],8)
 req(list(modes)==list(paths),'exact source modes for all331')
 old={x[7:] for x in prior_core.namelist()if x.startswith('source/')}
 req(len(old)==272 and old<=set(paths) and len(set(paths)-old)==59,'exact old272 plus59')
 change={'native-evaluation/voxel-opt/native/build.sh','native-evaluation/voxel-opt/native/exports.map'};actual=set()
 for name,h in paths.items():
  f=stage/name;b=pin(f,h);b.decode('utf8');req(b'\0'not in b and not f.is_symlink(),'bounded closed source text')
  req(stat.S_IMODE(f.stat().st_mode)==modes[name],'exact reviewed native source mode')
  if name in old:
   if b!=prior_core.read('source/'+name):actual.add(name)
   req(modes[name]==prior_core.getinfo('source/'+name).external_attr>>16&0o777,'unchanged prior exact source mode')
 req(actual==change,'only reviewed two old native files differ')
 # Constrain the actual source leaf set to the exact closure (not merely
 # validate listed subset), and reject symlinks anywhere in source tree.
 observed=set()
 for f in (stage/'native-evaluation').rglob('*'):
  req(not f.is_symlink(),'no symlink in staged native closure')
  if f.is_dir():continue
  req(f.is_file(),'regular native leaf');observed.add(f.relative_to(stage).as_posix())
 req(observed==set(paths),'no hidden native source leaves')
 symbols=pin(stage/'exports126.txt',EXPORTS,32768).decode('ascii').splitlines();req(len(symbols)==len(set(symbols))==126,'exact reviewed export set')
 return set(symbols)
def native_proof(native,old_dex,old_elf,expected_exports=None):
 b=pin(native,NATIVE,4*1024*1024);req(len(b)==NATIVE_SIZE,'exact separate DSO bytes')
 e=p.elf(b);want=set(old_dex['native'])|set(NEW_NATIVE)
 req(len(NEW_NATIVE)==26 and not set(old_dex['native'])&set(NEW_NATIVE) and len(want)==126 and e['exports']==want and old_elf['exports']==set(old_dex['native']),'exact old100+new26 exports no namespace drift')
 req(expected_exports is None or e['exports']==expected_exports,'exact source closure symbols')
 req(e['needed']==old_elf['needed']==p.NEEDED and e['loads']==4,'same dependency set and four 16KiB segments')
 return b
def dual_rebuild(a,b):
 # Exact separate A/B equality and distinct closed files; independent build
 # provenance itself is a separately reviewed external process, not inferred
 # from comparing identical bytes.
 req(a.resolve()!=b.resolve() and not os.path.samefile(a,b),'distinct A/B rebuild artifacts required')
 aa=pin(a,NATIVE,4*1024*1024);bb=pin(b,NATIVE,4*1024*1024)
 req(aa==bb and len(aa)==NATIVE_SIZE,'exact canonical separate A/B native bytes')
def review(path,h):
 # Deliberately no approved review record in this WIP. Parent/reviewer
 # independently create and communicate exact SHA after actual UI freeze.
 # This function checks the record shape, never generates approval.
 d=p.loads(pin(path,h,8192));keys={'schema_version','package','version','mode','source_manifest_sha256','java_list_sha256','dex_sha256','dex_bytes','dex_classlist_sha256','dex_class_count','native_sha256','native_closure_sha256','native_modes_sha256','native_exports_sha256','source_commit','source_tree'}
 req(type(d)is dict and set(d)==keys and type(d['schema_version'])is int and d['schema_version']==1 and d['package']==NEXT and d['version']=='0.25.0'and d['mode']=='separate_next_test','exact independently reviewed next record')
 for n in ('source_manifest_sha256','java_list_sha256','dex_sha256','dex_classlist_sha256','native_sha256','native_closure_sha256','native_modes_sha256','native_exports_sha256'):req(type(d[n])is str and re.fullmatch('[0-9a-f]{64}',d[n]),'review exact SHA '+n)
 req(d['native_sha256']==NATIVE and d['native_closure_sha256']==CLOSURE and d['native_modes_sha256']==MODES and d['native_exports_sha256']==EXPORTS,'review must pin this exact separate build')
 req(all(type(d[n])is str and re.fullmatch('[0-9a-f]{40}',d[n])for n in ('source_commit','source_tree')),'review exact source tree/commit')
 req(type(d['dex_bytes'])is int and 112<=d['dex_bytes']<=4*1024*1024 and type(d['dex_class_count'])is int and 642<d['dex_class_count']<=1024,'reviewed bounded DEX')
 return d
def sources(root,listing,reviewed,old_list):
 req(root.is_dir()and not root.is_symlink(),'closed Java source directory')
 raw=pin(listing,reviewed['java_list_sha256'],65536);rows=raw.decode('ascii').splitlines();want={}
 for l in rows:
  m=re.fullmatch(r'([a-f0-9]{64})  (io/opencore/voxelpreview/([A-Za-z0-9]+)\.java)',l);req(m is not None and m[2]not in want,'reviewed Java source entry');want[m[2]]=m[1]
 old={}
 for l in pin(old_list,OLDSOURCES,65536).decode('ascii').splitlines():
  m=re.fullmatch(r'([a-f0-9]{64})  (io/opencore/voxelpreview/([A-Za-z0-9]+)\.java)',l);req(m is not None,'prior Java source entry');old[m[2]]=m[1]
 expected=set(old)|{'io/opencore/voxelpreview/'+x+'.java' for x in FINITE_ROOTS}
 req(len(old)==74 and len(want)==87 and set(want)==expected,'exact old74 plus proposed13 finite roots, no new telemetry/helper namespace')
 observed={}
 for f in root.rglob('*'):
  req(not f.is_symlink(),'no Java source symlink')
  if f.is_dir():continue
  name=f.relative_to(root).as_posix();req(name in want,'no unreviewed Java leaf')
  b=pin(f,want[name]);req(re.search(rb'(?m)^package io\.opencore\.voxelpreview;\s*$',b)is not None,'unchanged Java namespace')
  req(b'\0'not in b,'text Java');b.decode('utf8')
  # Defensive explicit boundary: same-package getFilesDir is allowed;
  # cross-package contexts/path discovery/installer/network construction
  # are not part of this reviewed no-migration/no-update test source.
  req(re.search(rb'createPackageContext|/data/(?:user|data)/|getExternalFilesDir|getExternalStorage|android\.permission\.|java\.net\.|android\.net\.http|URLConnection|PackageInstaller|ACTION_INSTALL_PACKAGE|REQUEST_INSTALL_PACKAGES|ProcessBuilder|Runtime\.getRuntime\(\)\.exec|setPackage\(|setComponent\(',b)is None,'no explicit cross-package data/network/installer path')
  observed[name]=b
 req(set(observed)==set(want),'complete exact Java source list')
 req(sha(observed['io/opencore/voxelpreview/FiniteScene3DPreview.java'])==BINDER,'exact native26 binder with sole production library')
 return observed
def verify_commit(repo,reviewed,manifest,java):
 commit,tree=reviewed['source_commit'],reviewed['source_tree']
 req(p.git(repo,'rev-parse',commit+'^{tree}').decode().strip()==tree,'exact reviewed source commit/tree')
 pref='native-evaluation/voxel-opt/android/'
 req(p.git(repo,'show',commit+':'+pref+'AndroidManifest.xml')==manifest,'exact reviewed committed original manifest')
 entries=set()
 for row in p.git(repo,'ls-tree','-r','-z',commit,'--',pref+'src').split(b'\0'):
  if not row:continue
  meta,n=row.split(b'\t',1);mode,kind,oid=meta.split();req(mode==b'100644'and kind==b'blob','regular committed Java source');entries.add(n.decode('utf8')[len(pref+'src/'):])
 req(entries==set(java),'complete reviewed committed Java source set')
 for n,b in java.items():req(p.git(repo,'show',commit+':'+pref+'src/'+n)==b,'exact reviewed committed Java bytes')
def verify_native_commit(repo,reviewed,native_stage):
 commit=reviewed['source_commit'];rows={}
 for row in p.git(repo,'ls-tree','-r','-z',commit,'--','native-evaluation').split(b'\0'):
  if not row:continue
  meta,n=row.split(b'\t',1);mode,kind,oid=meta.split();rows[n.decode('utf8')]=(mode,kind,oid.decode())
 for line in pin(native_stage/'source-closure.sha256',CLOSURE,131072).decode('ascii').splitlines():
  h,n=line.split('  ',1);f=native_stage/n;b=pin(f,h)
  mode,kind,oid=rows[n]
  req(kind==b'blob'and mode==(b'100755'if f.stat().st_mode&0o111 else b'100644')and oid==hashlib.sha1(b'blob '+str(len(b)).encode()+b'\0'+b).hexdigest(),'exact committed native leaf bytes/mode')
def dex_proof(raw,old,reviewed,classlist):
 req(len(raw)==reviewed['dex_bytes'] and sha(raw)==reviewed['dex_sha256'],'exact independently compiled reviewed D8 bytes')
 d=p.dex(raw);want=dict(old['native'],**NEW_NATIVE)
 req(len(want)==126 and d['native']==want,'old100 JVM prototypes unchanged + exact finite26; JNI Java namespace unchanged')
 req(old['classes']<=d['classes'],'all old642 DEX classes retained')
 # Approval exact full independent class list is mandatory; root matching
 # alone is not sufficient to prove reviewed methods.
 cb=pin(classlist,reviewed['dex_classlist_sha256'],131072)
 rows=cb.decode('ascii').splitlines();req(rows==sorted(set(rows)) and len(rows)==reviewed['dex_class_count'] and set(rows)==d['classes'],'exact independently approved full DEX classlist')
 q='Lio/opencore/voxelpreview/'
 for name in d['classes']:
  req(name.startswith(q)and name.endswith(';')and re.fullmatch('[A-Za-z0-9_$]+',name[len(q):-1]),'Java DEX namespace, no appId rewrite')
  if name not in old['classes']:
   root=name[len(q):-1].split('$',1)[0]
   req(root in FINITE_ROOTS or root in ('LauncherActivity','StreamingEntryGate'),'new finite or exact shared nested class')
   req(re.search('Host|Test|Fixture|Fake|Debug|ColdOwner|PhoneProcess|PerfWindow|OwnedRouteDiagnostics',root) is None,'no new diagnostics/test helper')
 return d
def signer_values(s,cert,pub):
 req(all(type(x)is str and re.fullmatch('[0-9a-f]{64}',x) for x in (cert,pub))and cert!=p.SIGNER and pub!=p.PUBKEY,'distinct approved next test certificate/public key (never prior signer)')
 req('Number of signers: 1'in s.splitlines()and 'Verified using v3 scheme (APK Signature Scheme v3): true'in s.splitlines(),'actual single v3 signer')
 req(re.findall(r'^Signer #1 certificate SHA-256 digest: ([0-9a-f]{64})$',s,re.M)==[cert] and re.findall(r'^Signer #1 public key SHA-256 digest: ([0-9a-f]{64})$',s,re.M)==[pub],'exact approved new signer')
def review_binding(reviewed,review_sha,actual_axml,public_key):
 # Every field is used only after exact reviewed source, DEX, native and
 # actual signer checks. This explicit binding accompanies the accepted APK
 # hash so the separate Core assembler can reject mixed review records.
 return {**{n:reviewed[n] for n in ('source_commit','source_tree','source_manifest_sha256','java_list_sha256','dex_sha256','dex_bytes','dex_classlist_sha256','native_closure_sha256','native_modes_sha256','native_exports_sha256')},
         'review_sha256':review_sha,'signer_public_key_sha256':public_key,'next_manifest_axml_sha256':sha(actual_axml)}
def signed(a):
 ingress();r=review(a.review,a.review_sha);old,oc,od,oe=old_archive(a.old_apk,a.old_core,a.tools)
 req(a.apk.name=='OpenCoreVoxelPreviewNext-0.25.0-arm64.apk','distinct next test artifact name')
 raw,z=p.zipcheck(a.apk,16*1024*1024);req(sha(raw)==a.apk_sha and set(z.namelist())==p.APK_SET,'exact signed next archive pin/entries')
 for n in p.APK_SET:
  if n.startswith('assets/license/'):req(z.read(n)==old.read(n),'exact old license bytes')
 acts=binary_manifest(old.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'))
 d=dex_proof(z.read('classes.dex'),od,r,a.classlist);syms=closure(a.native_stage,oc);b=native_proof(a.native,od,oe,syms);dual_rebuild(a.native,a.native_rebuild_b);req(z.read(p.NATIVE)==b,'signed candidate exact approved native')
 # No unsigned acceptance and no signer generation. Full exact source
 # and source-tree proof must accompany artifact.
 manifest=pin(a.android/'AndroidManifest.xml',r['source_manifest_sha256'],16384);source_manifest(pin(a.old_manifest,OLDMAN,16384),manifest)
 java=sources(a.android/'src',a.java_list,r,N/'release-024-class-allowlist/reviewed-sources.sha256');verify_commit(a.repo,r,manifest,java);verify_native_commit(a.repo,r,a.native_stage)
 signer_values(p.cmd(a.tools/'apksigner','verify','--verbose','--print-certs',a.apk).decode(),a.signer,a.public_key)
 p.cmd(a.tools/'zipalign','-c','-P','16','4',a.apk);req(p.cmd(a.tools/'aapt2','dump','permissions',a.apk).decode().strip()=='package: '+NEXT,'official no permissions for distinct package')
 offset=p.local_native_align(raw,z);req(sha(read(a.apk,16*1024*1024))==a.apk_sha,'same signed bytes after tools')
 return {'status':'ok','scope':'distinct_next_test_not_upgrade_not_phone','package':NEXT,'version':'0.25.0','apk_sha256':a.apk_sha,'signer_sha256':a.signer,'min_api':29,'target_api':35,'permissions':0,'activities':acts,'exported_activities':1,'java_classes':len(d['classes']),'jni_exports':126,'native_sha256':NATIVE,'native_data_offset':offset,'native_source_count':331,'all_native_source_modes_verified':True,'old_fallback_unchanged':True,'data_migration':False,'network':False,'physical_install_tested':False,**review_binding(r,a.review_sha,z.read('AndroidManifest.xml'),a.public_key)}
def stage(a):
 ingress();r=review(a.review,a.review_sha);old,oc,od,oe=old_archive(a.old_apk,a.old_core,a.tools)
 manifest=pin(a.android/'AndroidManifest.xml',r['source_manifest_sha256'],16384);nextxml=next_manifest(pin(a.old_manifest,OLDMAN,16384),manifest)
 java=sources(a.android/'src',a.java_list,r,N/'release-024-class-allowlist/reviewed-sources.sha256');verify_commit(a.repo,r,manifest,java);syms=closure(a.native_stage,oc);native_proof(a.native,od,oe,syms);dual_rebuild(a.native,a.native_rebuild_b);verify_native_commit(a.repo,r,a.native_stage)
 # Prepare only private fresh source tree. No Android tool/build/sign.
 out=a.out.resolve();req(not out.exists()and not out.is_relative_to(a.repo.resolve())and not out.is_relative_to(HERE),'fresh scratch outside repository');out.mkdir(mode=0o700,parents=False)
 (out/'AndroidManifest.xml').write_bytes(nextxml)
 for n,b in java.items():
  f=out/'src'/n;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(b)
 return {'status':'ok','scope':'source_stage_only_not_signed_or_built','package':NEXT,'version':'0.25.0','source_tree':r['source_tree'],'staged_manifest_sha256':sha(nextxml),'java_count':len(java),'native_source_count':331,'all_native_source_modes_verified':True,'native_sha256':NATIVE,'physical_install_tested':False}
def assemble_unsigned(a):
 req(a.authorize_unsigned_build,'explicit future unsigned test build switch required')
 ingress();r=review(a.review,a.review_sha);old,oc,od,oe=old_archive(a.old_apk,a.old_core,a.tools)
 manifest=pin(a.android/'AndroidManifest.xml',r['source_manifest_sha256'],16384);nextxml=next_manifest(pin(a.old_manifest,OLDMAN,16384),manifest)
 java=sources(a.android/'src',a.java_list,r,N/'release-024-class-allowlist/reviewed-sources.sha256');verify_commit(a.repo,r,manifest,java)
 syms=closure(a.native_stage,oc);lib=native_proof(a.native,od,oe,syms);dual_rebuild(a.native,a.native_rebuild_b);verify_native_commit(a.repo,r,a.native_stage)
 out=a.out.resolve();req(not out.exists()and not out.is_relative_to(a.repo.resolve())and not out.is_relative_to(HERE),'fresh private unsigned output directory outside repo')
 # Work only inside a disposable sibling scratch. On any failure
 # no output artifact exists. No signing, credentials, keytool, publish.
 def run(*args):subprocess.run([str(x)for x in args],check=True,timeout=300)
 with tempfile.TemporaryDirectory(prefix='next-unsigned-',dir=out.parent) as d:
  t=Path(d);(t/'classes').mkdir();(t/'dex').mkdir();(t/'AndroidManifest.xml').write_bytes(nextxml)
  files=[]
  for n,b in sorted(java.items()):
   f=t/'src'/n;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(b);files.append(f)
  run(a.javac,'-source','8','-target','8','-classpath',a.jar,'-encoding','UTF-8','-d',t/'classes',*files)
  run(a.tools/'d8','--release','--min-api','29','--lib',a.jar,'--output',t/'dex',*sorted((t/'classes').rglob('*.class')))
  req(list((t/'dex').iterdir())==[t/'dex/classes.dex'],'single DEX output')
  dex=read(t/'dex/classes.dex',4*1024*1024);dproof=dex_proof(dex,od,r,a.classlist)
  run(a.tools/'aapt2','link','-I',a.jar,'--manifest',t/'AndroidManifest.xml','-o',t/'base.zip')
  with zipfile.ZipFile(t/'base.zip','a')as z:
   req(set(z.namelist())=={'AndroidManifest.xml','resources.arsc'},'empty base package')
   z.write(t/'dex/classes.dex','classes.dex',compress_type=zipfile.ZIP_DEFLATED)
   f=t/'libvoxelpreview.so';f.write_bytes(lib);z.write(f,p.NATIVE,compress_type=zipfile.ZIP_STORED)
   for n in sorted(p.APK_SET):
    if n.startswith('assets/license/'):
     f=t/n;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(old.read(n));z.write(f,n,compress_type=zipfile.ZIP_DEFLATED)
  run(a.tools/'zipalign','-P','16','-f','4',t/'base.zip',t/'aligned.zip')
  raw,z=p.zipcheck(t/'aligned.zip',16*1024*1024);req(set(z.namelist())==p.APK_SET and z.read('classes.dex')==dex and z.read(p.NATIVE)==lib,'exact one unsigned DEX/native with reviewed licenses')
  for n in p.APK_SET:
   if n.startswith('assets/license/'):req(z.read(n)==old.read(n),'exact old license')
  binary_manifest(old.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'));off=p.local_native_align(raw,z)
  req(p.cmd(a.tools/'aapt2','dump','permissions',t/'aligned.zip').decode().strip()=='package: '+NEXT,'official zero permissions')
  run(a.tools/'zipalign','-c','-P','16','4',t/'aligned.zip')
  # This builder never calls apksigner sign. Require verifier not to accept
  # the resulting bytes as signed; keep name explicitly unsigned.
  v=subprocess.run([str(a.tools/'apksigner'),'verify',str(t/'aligned.zip')],capture_output=True,timeout=30)
  req(v.returncode!=0,'unexpected signed verification result for unsigned stage')
  out.mkdir(mode=0o700,parents=False)
  artifact=out/'OpenCoreVoxelPreviewNext-0.25.0-arm64.unsigned.apk';artifact.write_bytes(raw)
 return {'status':'ok','scope':'unsigned_next_test_only_not_installable_not_published','package':NEXT,'artifact_name':artifact.name,'sha256':sha(raw),'native_data_offset':off,'dex_classes':len(dproof['classes']),'physical_install_tested':False}
def prep_native(a):
 ingress();_,oc,od,oe=old_archive(a.old_apk,a.old_core,a.tools);syms=closure(a.native_stage,oc);b=native_proof(a.native,od,oe,syms)
 return {'status':'ok','scope':'preliminary_existing_separate_ARM_native_only_no_UI_or_APK','native_sha256':sha(b),'native_bytes':len(b),'native_closure_sha256':CLOSURE,'native_source_count':331,'all_native_source_modes_verified':True,'jni_exports':126,'old_fallback_verified':True,'permissions_or_UI_claim':False}
def main():
 ap=argparse.ArgumentParser(description=__doc__);sub=ap.add_subparsers(dest='command',required=True)
 for mode in ('native-proof','stage','assemble-unsigned','signed'):
  q=sub.add_parser(mode)
  for n in ('old-apk','old-core','tools','native','native-stage'):q.add_argument('--'+n,type=Path,required=True)
  if mode!='native-proof':
   for n in ('android','old-manifest','repo','review','java-list','native-rebuild-b'):q.add_argument('--'+n,type=Path,required=True)
   q.add_argument('--review-sha',required=True)
  if mode in ('stage','assemble-unsigned'):q.add_argument('--out',type=Path,required=True)
  if mode=='assemble-unsigned':
   for n in ('jar','javac','classlist'):q.add_argument('--'+n,type=Path,required=True)
   q.add_argument('--authorize-unsigned-build',action='store_true')
  if mode=='signed':
   for n in ('apk','classlist'):q.add_argument('--'+n,type=Path,required=True)
   for n in ('apk-sha','signer','public-key'):q.add_argument('--'+n,required=True)
 a=ap.parse_args()
 try:print(json.dumps({'native-proof':prep_native,'stage':stage,'assemble-unsigned':assemble_unsigned,'signed':signed}[a.command](a),indent=2,sort_keys=True))
 except (ValueError,KeyError,TypeError,OSError,UnicodeError,struct.error,ET.ParseError,zipfile.BadZipFile,subprocess.SubprocessError,StopIteration)as e:print('next test gate rejected: '+type(e).__name__+': '+str(e),file=sys.stderr);return 2
 return 0
if __name__=='__main__':sys.exit(main())
