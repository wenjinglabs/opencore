#!/usr/bin/env python3
"""Independent .24 candidate artifact/source gate over exact signed .23.
No signing, native build, install, publication, deployment or live endpoint.
"""
import argparse,copy,hashlib,importlib.util,json,os,re,stat,struct,subprocess,sys,zipfile
from pathlib import Path
R=Path(__file__).resolve().parent;N=R.parent
BASE=N/'release-023-candidate-gate/gate.py'
if hashlib.sha256(BASE.read_bytes()).hexdigest()!='6b264aef7f90d86deee2c10d1a9dbdf17e668d41229d9b56b699843886e1b8c0':raise RuntimeError('reviewed .23 parser/gate pin')
spec=importlib.util.spec_from_file_location('gate023',BASE);old=importlib.util.module_from_spec(spec);spec.loader.exec_module(old);p=old.p;req,sha=p.req,p.sha
APK023='7af1a81561bfb30dfe54951ca1c1cb3e3e2df479a70108a608b78abf0ef61467';CORE023='f5e1bd6d679044d7e8a1660fba98f827d5c496624c30cc56bc59a809f5626435'
PREV_LOCAL='6cf9ad3f26fde5bed134ab840fdb143cdd66a192';PREV_REMOTE='9a98a27664ed1f3fda821f0c74c7e83af2b0d9cf';PREV_TREE='138f92a72fa4a4091a1fd039cd8a8a9d9ec3fe4d'
NATIVE_SHA=old.NATIVE_SHA;NATIVE_BYTES=old.NATIVE_BYTES
INGRESS={'src/schema.mjs':'4734a5c30cef987cf57a198cfc25f5b41116ee04f70597cfb9780240e7faf1dd','src/worker.mjs':'c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc','migrations/0001_native_preview.sql':'91980b1815290c4ac585e70fdecacd3d398b72f4fb1b3709bb6210cb9cad26f3'}
ANDROID=p.ANDROID;PREFIX='native-evaluation/voxel-opt/android/src/';MAN='native-evaluation/voxel-opt/android/AndroidManifest.xml'
# Exact independently compiled D8/source inventory from frozen reviewed
# candidate assembly. No namespace-only or caller-constructed approval.
APPROVED_ADD_SHA='83c559cfc8484f71ce836bfa3134dff56d53b1857b5f8d72f10859c126afbf2b';APPROVED_REMOVE_SHA='e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855';APPROVED_SOURCE_SHA='58aedcd2ff874e17eeb883a766ab1b6d57a6e31dd1bf2249572552625ad73bb7';APPROVED_ADD_COUNT=25;APPROVED_REMOVE_COUNT=0;APPROVED_DEX_SHA='c1c71dc422af6fb27340643749abe42c91f859ba82e3bf020e80318e14e5f638';APPROVED_DEX_BYTES=692564
APPROVED_FULL_SHA='628bdaa38bfe1b3ad478dc38ccf16c3553e7b53698b4984c11ba7da4ed2c6dc6';APPROVED_MANIFEST_SHA='6114c0c7247b639a8426bd9bad7163aca010b5ef66519fc0e69c38bc2c66af12'

def previous(apk,core):
 a,b=old.old.archive(apk,16*1024*1024,1794663,APK023);c,z=old.old.archive(core,32*1024*1024,1630938,CORE023)
 req(set(b.namelist())==p.APK_SET,'exact prior single DEX/DSO eight members');raw=b.read(p.NATIVE);req(raw==z.read(p.NATIVE)and sha(raw)==NATIVE_SHA and len(raw)==NATIVE_BYTES,'prior signed native exact')
 d=p.dex(b.read('classes.dex'));e=p.elf(raw)
 req(len(d['classes'])==617 and len(d['native'])==100 and e['exports']==set(d['native']),'prior exact617/100 DEX/ELF')
 req(e['needed']==p.NEEDED and e['loads']==4,'prior dependencies/alignment');req(sha(z.read(p.TYPED))==p.OLD_TYPED and len(p.elf(z.read(p.TYPED))['exports'])==24,'prior typed24')
 sources={n for n in z.namelist()if n.startswith('source/')};req(len(sources)==272 and len(z.namelist())==280 and set(z.namelist())==sources|p.CORE_META,'prior exact Core closure')
 m=p.loads(z.read('manifest.json'));req(m['version']=='0.23.0'and m['source_remote_commit']==PREV_REMOTE and m['source_tree']==PREV_TREE,'prior exact release metadata')
 return b,z,d,e

def ingress_unchanged(base=None,repo=None,commit=None):
 base=base or N/'native-preview-telemetry'
 for rel,pin in INGRESS.items():
  req(sha(p.read(base/rel,512*1024))==pin,'unchanged released .23 Worker schema/handler/migration')
  if commit is not None:req(sha(p.git(repo,'show',commit+':native-evaluation/native-preview-telemetry/'+rel))==pin,'committed exact released .23 Worker')

def manifest_nodes(before,after):
 a=copy.deepcopy(before);k=(ANDROID,'versionCode');v=(ANDROID,'versionName');req(type(a[1].get(k))is int and a[1][k]==23 and a[1].get(v)=='0.23.0','prior exact .23 manifest')
 app=[x for x in a[2]if x[0]==(None,'application')];req(len(app)==1 and len(app[0][2])==8,'prior eight Activities')
 a[1][k]=24;a[1][v]='0.24.0';req(old.exact_types(a,after),'version-only full typed manifest equality');return 8
def manifest_pair(a,b):return manifest_nodes(p.axml(a),p.axml(b))
def source_manifest_pair(a,b):
 req(a.count(b'android:versionCode="23"')==a.count(b'android:versionName="0.23.0"')==1,'prior exact source manifest version')
 req(a.replace(b'android:versionCode="23"',b'android:versionCode="24"').replace(b'android:versionName="0.23.0"',b'android:versionName="0.24.0"')==b,'source manifest exact version-only bytes')

def allowed_class(name,removed=False):
 q='Lio/opencore/voxelpreview/';req(name.startswith(q)and name.endswith(';'),'candidate DEX class package')
 n=name[len(q):-1];req(re.fullmatch('[A-Za-z0-9_$]+',n)is not None,'canonical DEX class descriptor')
 req(re.search('Host|Test|Fixture|Fake|Debug|OwnedRouteDiagnostics|PerfWindow|PhoneProcess|ColdOwner|SurfaceProbe',n)is None,'no test/host/unapproved metrics helper')
 root=n.split('$',1)[0]
 allowed=(root in ('EditableScene3DManualActivity','EditableScene3DManualSession')and '$' in n)or(not removed and root=='EditableScene3DInteractiveTicker')
 req(allowed,'only approved editable interactive nested/ticker class families');return True

def dex_contract(prior,cur,expected_add=None,expected_remove=None,full=True):
 req(len(prior['classes'])==617 and len(prior['native'])==100,'exact prior617/100 baseline')
 req(cur['native']==prior['native'],'all100 previous native names and JVM prototypes exact unchanged')
 added=cur['classes']-prior['classes'];removed=prior['classes']-cur['classes']
 for n in added:allowed_class(n)
 for n in removed:allowed_class(n,True)
 req('Lio/opencore/voxelpreview/EditableScene3DInteractiveTicker;' in added,'actual added ticker class')
 if full:
  req(expected_add is not None and expected_remove is not None and added==expected_add and removed==expected_remove,'exact independent reviewed descriptor add/remove list required')
  req(len(cur['classes'])==642 and sha(('\n'.join(sorted(cur['classes']))+'\n').encode('ascii'))==APPROVED_FULL_SHA,'exact independently reviewed full642 descriptor set')
 return added,removed

def classlist(path,pin,removed=False):
 expected=APPROVED_REMOVE_SHA if removed else APPROVED_ADD_SHA;count=APPROVED_REMOVE_COUNT if removed else APPROVED_ADD_COUNT
 req(pin==expected and re.fullmatch('[0-9a-f]{64}',pin or '')is not None and count>=0,'independent exact approved list pin required')
 # Exact empty removal list (if reviewed) is supported, but arbitrary missing
 # file/test bypass is not. Read bounded regular file even for size zero.
 st=path.stat();req(stat.S_ISREG(st.st_mode)and st.st_size<=65536,'regular exact descriptor list');b=path.read_bytes();req(len(b)==st.st_size and sha(b)==pin,'reviewed exact descriptor list SHA')
 rows=b.decode('ascii').splitlines();req(len(rows)==count and rows==sorted(set(rows)),'exact sorted descriptor list cardinality')
 for x in rows:allowed_class(x,removed)
 return set(rows)

def verify_sources(repo,commit,tree,source_list,source_list_sha):
 req(re.fullmatch('[0-9a-f]{40}',commit)and re.fullmatch('[0-9a-f]{40}',tree),'source commit/tree format')
 req(p.git(repo,'rev-parse',commit+'^{tree}').decode().strip()==tree,'exact selected local source commit/tree')
 req(source_list_sha==APPROVED_SOURCE_SHA and re.fullmatch('[0-9a-f]{64}',source_list_sha or '')is not None,'independent reviewed exact source SHA list required')
 raw=p.read(source_list,65536);req(sha(raw)==source_list_sha,'exact approved source list SHA')
 hashes={}
 for l in raw.decode('ascii').splitlines():
  m=re.fullmatch('([0-9a-f]{64})  (io/opencore/voxelpreview/[A-Za-z0-9]+\\.java)',l);req(m is not None and m[2]not in hashes,'approved source record');hashes[m[2]]=m[1]
 req(len(hashes)==74,'exact74 signed Java source files')
 entries={}
 for row in p.git(repo,'ls-tree','-r','-z',commit,'--',PREFIX).split(b'\0'):
  if not row:continue
  meta,n=row.split(b'\t',1);mode,kind,oid=meta.split();n=n.decode('utf8');req(mode==b'100644'and kind==b'blob'and n.startswith(PREFIX),'committed source regular file');entries[n[len(PREFIX):]]=oid.decode()
 req(set(entries)==set(hashes),'committed source names exactly reviewed74')
 total=0
 for name,pin in hashes.items():
  b=p.git(repo,'show',commit+':'+PREFIX+name);req(0<len(b)<=1024*1024 and b'\0'not in b and sha(b)==pin,'committed reviewed exact source hash '+name);b.decode('utf8');total+=len(b);req(hashlib.sha1(b'blob '+str(len(b)).encode()+b'\0'+b).hexdigest()==entries[name],'exact committed blob identity')
 req(p.git(repo,'show',commit+':'+PREFIX+'io/opencore/voxelpreview/EditableScene3DPreview.java')==old.expected_binder(),'same exact editable binder code')
 srcman=p.git(repo,'show',commit+':'+MAN);source_manifest_pair(p.git(repo,'show',PREV_LOCAL+':'+MAN),srcman);req(sha(srcman)==APPROVED_MANIFEST_SHA,'exact reviewed final manifest SHA')
 ingress_unchanged(repo=repo,commit=commit)
 return {'java_count':len(hashes),'java_text_bytes':total,'source_hash_list_sha256':source_list_sha,'manifest_sha256':sha(srcman)}

def core_readme_pair(before,after):
 req(before.count(b'OpenCore native core 0.23.0;')==1 and before.replace(b'OpenCore native core 0.23.0;',b'OpenCore native core 0.24.0;')==after,'Core README version-only exact')

def core_contract(oldcore,newcore,native):
 src={n for n in oldcore.namelist()if n.startswith('source/')};req(len(src)==272 and set(newcore.namelist())==set(oldcore.namelist())==src|p.CORE_META,'exact same 272 source/280 entries')
 req(newcore.read(p.NATIVE)==oldcore.read(p.NATIVE)==native and sha(native)==NATIVE_SHA,'unchanged exact native')
 for n in src|p.CORE_META-{'manifest.json','README.txt'}:
  req(newcore.read(n)==oldcore.read(n),'unchanged exact source/native/typed/header/license member '+n)
 for n in src:req(newcore.getinfo(n).external_attr>>16==oldcore.getinfo(n).external_attr>>16,'exact source mode')
 for i in newcore.infolist():req(i.date_time==(1980,1,1,0,0,0)and i.compress_type==zipfile.ZIP_DEFLATED and stat.S_ISREG(i.external_attr>>16),'exact canonical Core regular entry')
 total=sum(len(newcore.read(n))for n in src);req(total==1807149,'exact prior closure total');return src,total

def actual_apk(a):
 oldapk,oldcore,prev,prevelf=previous(a.old_apk,a.old_core);ingress_unchanged()
 req(re.fullmatch('[0-9a-f]{64}',a.apk_sha or '')is not None,'exact approved candidate signed hash required')
 raw,z=old.old.archive(a.apk,16*1024*1024,None,a.apk_sha);req(set(z.namelist())==set(oldapk.namelist())==p.APK_SET,'exact eight APK members single arm64 DSO and DEX')
 for n in p.APK_SET:
  if n.startswith('assets/license/'):req(z.read(n)==oldapk.read(n),'old licenses exact')
 p.signature_and_alignment(a.old_apk,a.tools);p.signature_and_alignment(a.apk,a.tools)
 req(sha(p.read(a.old_apk,16*1024*1024))==APK023 and sha(p.read(a.apk,16*1024*1024))==a.apk_sha,'artifact hash recheck after official signature/alignment/permission checks')
 off=p.local_native_align(raw,z);acts=manifest_pair(oldapk.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'))
 draw=z.read('classes.dex');d=p.dex(draw);added,removed=dex_contract(prev,d,classlist(a.approved_add,a.approved_add_sha),classlist(a.approved_remove,a.approved_remove_sha,True))
 # Independent complete source D8 when reviewed can prove actual bodies too.
 req(APPROVED_DEX_BYTES>0 and len(draw)==APPROVED_DEX_BYTES and sha(draw)==APPROVED_DEX_SHA,'exact independently compiled reviewed candidate DEX bytes')
 native=z.read(p.NATIVE);req(native==oldapk.read(p.NATIVE)==oldcore.read(p.NATIVE)and sha(native)==NATIVE_SHA,'unchanged signed ARM64 native')
 e=p.elf(native);req(e==prevelf and e['exports']==set(d['native'])and len(e['exports'])==100,'exact same100 JNI symbols/deps/alignment')
 proof=verify_sources(a.repo,a.source_commit,a.tree,a.approved_sources,a.approved_sources_sha)
 return {'status':'ok','scope':'actual_signed_candidate_not_phone','version':'0.24.0','version_code':24,'apk_bytes':len(raw),'apk_sha256':sha(raw),'signer_sha256':p.SIGNER,'min_sdk':29,'target_sdk':35,'permissions':0,'activities':acts,'exported_activities':1,'prior_classes':617,'total_classes':len(d['classes']),'added_classes':len(added),'removed_classes':len(removed),'retained_prior_classes':len(prev['classes']&d['classes']),'dex_bytes':len(draw),'dex_sha256':sha(draw),'exact_independently_reviewed_dex':True,'native_jni':100,'unchanged_native_prototypes':100,'native_sha256':NATIVE_SHA,'native_bytes':len(native),'pt_load_16k':e['loads'],'native_data_offset':off,'source_commit':a.source_commit,'tree':a.tree,'source_proof':proof,'physical_install_tested':False}

def actual_core(a):
 report=actual_apk(a);prior_apk,prior,_,_=previous(a.old_apk,a.old_core)
 req(re.fullmatch('[0-9a-f]{64}',a.core_sha or '')is not None,'exact approved Core SHA');raw,z=old.old.archive(a.core,32*1024*1024,None,a.core_sha);_,apk=old.old.archive(a.apk,16*1024*1024,None,a.apk_sha)
 sources,total=core_contract(prior,z,apk.read(p.NATIVE));core_readme_pair(prior.read('README.txt'),z.read('README.txt'));req(re.fullmatch('[0-9a-f]{40}',a.remote_commit)is not None,'remote commit format')
 req(a.remote_repo.resolve()!=a.repo.resolve()and p.git(a.remote_repo,'rev-parse','--is-bare-repository').decode().strip()=='true','independent bare remote proof')
 req(p.git(a.remote_repo,'rev-parse','FETCH_HEAD').decode().strip()==a.remote_commit and p.git(a.remote_repo,'rev-parse','FETCH_HEAD^{tree}').decode().strip()==a.tree,'actual fetched remote matching commit/tree')
 fetched=p.read(a.remote_repo/'FETCH_HEAD',4096).decode('ascii').splitlines();req(len(fetched)==1 and fetched[0] in [a.remote_commit+"\t\t'"+a.remote_commit+"' of "+url for url in ('https://github.com/wenjinglabs/opencore','https://github.com/wenjinglabs/opencore.git')],'exact read-only GitHub fetch record')
 entries={}
 for row in p.git(a.repo,'ls-tree','-r','-z',a.source_commit,'--','native-evaluation').split(b'\0'):
  if row:
   meta,n=row.split(b'\t',1);mode,kind,oid=meta.split();entries[n.decode()]=(mode,kind,oid.decode())
 for n in sources:
  mode,kind,oid=entries[n[7:]];b=z.read(n);req(kind==b'blob'and mode in (b'100644',b'100755')and hashlib.sha1(b'blob '+str(len(b)).encode()+b'\0'+b).hexdigest()==oid and z.getinfo(n).external_attr>>16==(0o100755 if mode==b'100755'else 0o100644),'exact committed Core source blob/mode')
 m=p.loads(z.read('manifest.json'));before=p.loads(prior.read('manifest.json'));want=dict(before,version='0.24.0',apk_sha256=a.apk_sha,source_remote_commit=a.remote_commit,source_tree=a.tree)
 req(old.exact_types(m,want),'exact version/APK/source metadata only, no new claims')
 req(sha(z.read(p.TYPED))==p.OLD_TYPED and len(p.elf(z.read(p.TYPED))['exports'])==24,'unchanged separate typed24')
 rebuild=p.rebuilds(a.rebuild_dir,sources,z,z.read(p.NATIVE))
 return dict(report,scope='actual_signed_apk_and_core_not_phone',core_sha256=sha(raw),core_bytes=len(raw),core_source_count=len(sources),core_source_text_bytes=total,typed_abi=24,source_remote_commit=a.remote_commit,canonical_rebuilds=rebuild)

def main():
 parser=argparse.ArgumentParser(description=__doc__);subs=parser.add_subparsers(dest='mode',required=True)
 for mode in ('apk','core'):
  x=subs.add_parser(mode)
  for n in ('old-apk','old-core','apk','tools','repo','approved-add','approved-remove','approved-sources'):x.add_argument('--'+n,type=Path,required=True)
  for n in ('apk-sha','approved-add-sha','approved-remove-sha','approved-sources-sha','source-commit','tree'):x.add_argument('--'+n,required=True)
  if mode=='core':
   for n in ('core','remote-repo','rebuild-dir'):x.add_argument('--'+n,type=Path,required=True)
   for n in ('core-sha','remote-commit'):x.add_argument('--'+n,required=True)
 a=parser.parse_args()
 try:print(json.dumps(actual_apk(a)if a.mode=='apk'else actual_core(a),indent=2,sort_keys=True))
 except (ValueError,TypeError,KeyError,IndexError,UnicodeError,OSError,struct.error,zipfile.BadZipFile,subprocess.SubprocessError)as e:print('0.24 candidate gate rejected: '+type(e).__name__+': '+str(e),file=sys.stderr);return 2
 return 0
if __name__=='__main__':sys.exit(main())
