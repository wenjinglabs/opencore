#!/usr/bin/env python3
"""Independent 0.23 candidate preparation and later exact signed artifact gate.
Source-only prep over already-built reviewed native; never builds/signs/deploys.
"""
import argparse,copy,hashlib,importlib.util,json,os,re,stat,struct,subprocess,sys,zipfile,xml.etree.ElementTree as ET
from pathlib import Path
R=Path(__file__).resolve().parent;N=R.parent
BASE=N/'release-022-independent-audit/audit.py'
if hashlib.sha256(BASE.read_bytes()).hexdigest()!='404849bd5429a97d8dcd2fbbc8843fe54a7a4e285697d7a00fb6daff73b0034a':raise RuntimeError('prior audit pin')
spec=importlib.util.spec_from_file_location('audit022',BASE);old=importlib.util.module_from_spec(spec);spec.loader.exec_module(old);p=old.prior;req,sha=p.req,p.sha
NATIVE_SHA='8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1';NATIVE_BYTES=1456488
BINDER=N/'multi-y-editable-jni/tests/io/opencore/voxelpreview/EditableScene3DPreview.java';BINDER_SHA='23c96ef3ffafb649693e298c9eadde2a6a20c7076e8cb31a28849ef60cf924ca'
EXPORTS=N/'multi-y-editable-jni/results/combined-exports.txt';EXPORTS_SHA='b173fa7b92c6ea1260cb8a5ca3502898d31e9c1a4752447c10b862385e88b54c'
PREFIX='Java_io_opencore_voxelpreview_EditableScene3DPreview_nativeEditable3D'
METHODS={
 'Open':'(Landroid/content/Context;ZIIIIFFFI)J','RendererCreate':'(JJII)I','DefaultAcquire':'(JJII)J',
 'Control':'(JJJJJIFFFFF)I','Select':'(JJJJJJI)I','BeginShift':'(JJJJJIII)J','BeginTeleport':'(JJJJJIIIFFF)J',
 'Stage':'(JJJI)I','Commit':'(JJJI)I','Cancel':'(JJJ)I','TeleportCurrent':'(JJJJJFFF)I','Draw':'(JJJJJJ)I',
 'PresentDefault':'(JJJJJJJJJ)I','Edit':'(JJJJJJIJJJJI)I','Save':'(JJJJJ[B)I','Reconcile':'(JJJJJ)I',
 'Reset':'(JJ)I','DefaultRetire':'(JJJ)I','Release':'(JJ)I','ContextLost':'(JJ)I','Close':'(JJJJ)I',
 'PrepareDiscard':'(JJJJ)J','ConfirmDiscard':'(JJZ)I','PrepareCloseRecovery':'(JJJJJ)J','ConfirmCloseRecovery':'(JJZ)I','Info':'(J)[J',
}
NEW_NATIVE={PREFIX+k:v for k,v in METHODS.items()}
# Source-level reviewed binder: the one permitted integration transform is
# loading the existing sole production DSO, never the standalone test DSO.
def expected_binder():
 b=BINDER.read_bytes();req(sha(b)==BINDER_SHA and b.count(b'System.loadLibrary("editable3d")')==1,'reviewed binder pin')
 return b.replace(b'System.loadLibrary("editable3d")',b'System.loadLibrary("voxelpreview")')
def binder_source(candidate):req(candidate==expected_binder(),'exact reviewed26 binder declarations+single loader')
def source_pins():
 b=(R/'native-closure-pins.json').read_bytes();req(sha(b)=='6d498808f33479e96c507284beee82575ae28361d0daa874957cc7c36911fae6','reviewed staged native closure pin');d=p.loads(b)
 req(d['schema_version']==1 and d['baseline_core_sha256']==old.CORE_SHA and d['native_sha256']==NATIVE_SHA and d['native_source_count']==272,'native closure schema')
 req(len(d['added'])==25 and len(d['changed'])==2,'native closure counts')
 return {x['path']:x for x in d['added']},{x['path']:x for x in d['changed']}
def verify_closure(oldcore,records):
 # Record map: path -> (bytes, POSIX mode). Exact old247 minus2 changed,
 # plus25 specifically pinned text entries, no extra path or input.
 added,changed=source_pins();prev={x[7:] for x in oldcore.namelist()if x.startswith('source/')}
 req(len(prev)==247 and len(records)==272 and set(records)==prev|set(added) and not set(added)&prev and set(changed)<=prev,'exact prior247 plus25 source closure')
 total=0
 for name,(b,mode) in records.items():
  req(mode in (0o644,0o755)and 0<len(b)<=1024*1024 and b'\0'not in b,'bounded regular source text');b.decode('utf-8');total+=len(b)
  if name in added or name in changed:
   row=added.get(name)or changed[name];req(len(b)==row['bytes'] and sha(b)==row['sha256'] and oct(mode)==row['mode'],'exact staged added/changed bytes or mode')
  else:
   q=oldcore.getinfo('source/'+name);req(b==oldcore.read(q)and mode==(q.external_attr>>16)&0o777,'all prior untouched source exact')
 req(total==1807149,'exact closure bytes');return total
def from_dir(root):
 req(root.is_dir()and not root.is_symlink(),'closed regular source directory');rows={}
 for f in root.rglob('*'):
  req(not f.is_symlink(),'no source symlink')
  if f.is_dir():continue
  mode=f.stat().st_mode;req(stat.S_ISREG(mode),'regular staged source');rows[f.relative_to(root).as_posix()]=(p.read(f,1024*1024),mode&0o777)
 return rows
def exact_elf_contract(b,old_dex,old_elf):
 # Pin actual A/B artifact before untrusted parser and explicit symbol set
 # independently of new binder/DEX. No old ABI removed or broadened.
 req(len(b)==NATIVE_BYTES and sha(b)==NATIVE_SHA,'exact reviewed candidate native pin')
 e=p.elf(b);verify_elf_sets(e,old_dex,old_elf);return e

def verify_elf_sets(e,old_dex,old_elf):
 expected=set(old_dex['native'])|set(NEW_NATIVE)
 x=EXPORTS.read_bytes();req(sha(x)==EXPORTS_SHA,'reviewed native export pin');syms=set(x.decode().splitlines())
 req(len(old_dex['native'])==74 and set(old_dex['native'])==old_elf['exports'] and len(NEW_NATIVE)==26 and not set(old_dex['native'])&set(NEW_NATIVE),'exact old74/new26 disjoint')
 req(len(expected)==100 and e['exports']==expected==syms and e['needed']==old_elf['needed']==p.NEEDED,'exact100 names, no helper, same dependencies')
 req(e['loads']==4,'four 16KiB PT_LOAD')
 req({'eglSwapBuffers','eglQuerySurface','glBlitFramebuffer'}<=e['imports'],'actual existing EGL imports')
 return e

def exact_types(a,b):
 if type(a)is not type(b):return False
 if type(a)is dict:return set(a)==set(b)and all(exact_types(a[k],b[k])for k in a)
 if type(a)in(tuple,list):return len(a)==len(b)and all(exact_types(x,y)for x,y in zip(a,b))
 return a==b
ANDROID=p.ANDROID
NEW_ACTIVITY='.EditableScene3DManualActivity'
NEW_ROOTS={'EditableScene3DForm','EditableScene3DManualIntent','EditableScene3DManualActivity','EditableScene3DEntryHandoff','EditableScene3DManualSession','EditableScene3DPreview','EditableScene3DInfo','EditableScene3DRoute','EditableScene3DExecution','EditableScene3DOwnerPort','EditableScene3DJniCalls','EditableScene3DCpuPort'}
# New ordinary D8 synthetic lambdas may belong to exact modified existing
# classes, but a final gate additionally requires the exact independent
# reviewed class-addition allowlist pinned externally, no generic wildcard.
CHANGED_PRIOR_ROOTS={'LauncherActivity','StreamingEntryGate','EglOwnerLoop'}
def new_activity_axml():return ((None,'activity'),{(ANDROID,'name'):NEW_ACTIVITY,(ANDROID,'exported'):False,(ANDROID,'launchMode'):1,(ANDROID,'configChanges'):0x4a0},[])
def manifest_nodes(before,after):
 expected=copy.deepcopy(before);k=(ANDROID,'versionCode');v=(ANDROID,'versionName')
 req(type(expected[1].get(k))is int and expected[1][k]==22 and expected[1].get(v)=='0.22.0','exact baseline manifest')
 app=[n for n in expected[2]if n[0]==(None,'application')];req(len(app)==1 and len(app[0][2])==7,'baseline seven activities')
 expected[1][k]=23;expected[1][v]='0.23.0';app[0][2].append(new_activity_axml())
 # Complete typed comparison, including false != integer zero. Exact
 # source XML shape also independently compared at final stage.
 req(exact_types(expected,after),'only reviewed8th internal Activity+version allowed')
 return 8

def manifest_pair(before,after):return manifest_nodes(p.axml(before),p.axml(after))
def source_manifest_pair(before,after):
 a=ET.fromstring(before);b=ET.fromstring(after);ns='{'+ANDROID+'}';req(a.attrib[ns+'versionCode']=='22'and a.attrib[ns+'versionName']=='0.22.0','exact old source version');a.attrib[ns+'versionCode']='23';a.attrib[ns+'versionName']='0.23.0';app=a.find('application');req(app is not None and len(app)==7,'seven old source activities');ET.SubElement(app,'activity',{ns+'name':NEW_ACTIVITY,ns+'exported':'false',ns+'launchMode':'singleTop',ns+'configChanges':'orientation|screenSize|keyboardHidden'})
 def tree(t):return (t.tag,t.attrib,(t.text or '').strip(),[(tree(x),(x.tail or '').strip())for x in t])
 # XML formatting/tails ignored only to the extent of whitespace.
 req(tree(a)==tree(b),'source manifest exact addition only')

def class_allowed(name):
 root='Lio/opencore/voxelpreview/'
 if not name.startswith(root)or not name.endswith(';'):return False
 q=name[len(root):-1];stem=q.split('$',1)[0]
 if re.fullmatch('[A-Za-z0-9_$]+',q)is None:return False
 # Test helpers, fixtures, host JNI glue, diagnostic observer and arbitrary
 # new third-party code never allowed as DEX additions in this gate.
 if re.search(r'(?:Test|Fixture|Host|Fake|OwnedRouteDiagnostics|PerfWindow|SurfaceProbe|Debug)',q): return False
 return stem in NEW_ROOTS or stem in CHANGED_PRIOR_ROOTS and '$' in q

def dex_contract(before,after,approved_additions=None,full=True):
 req(len(before['classes'])==535 and before['classes']<=after['classes'],'all old535 classes retained')
 req(len(before['native'])==74 and not set(before['native'])&set(NEW_NATIVE),'baseline exactly74 native declarations')
 req(after['native']==dict(before['native'],**NEW_NATIVE),'exact old74 plus new26 native names/prototypes')
 added=after['classes']-before['classes'];req(all(class_allowed(n)for n in added),'only reviewed editable source class scope, no host/test/diagnostic helper')
 if full:
  req({'Lio/opencore/voxelpreview/'+x+';'for x in NEW_ROOTS}<=added,'all production reviewed editable top-level classes')
  req(approved_additions is not None and added==approved_additions,'exact independently approved added DEX class list required')
 return sorted(added)
APPROVED_CLASSES_SHA='706b1c8da1cb2b98ce0d7a6f8bd42ba3548d1a0053e7ff49fcbeede07842cab6'
def reviewed_classlist(path,pin):
 req(pin==APPROVED_CLASSES_SHA,'exact independently approved class-list SHA required');b=p.read(path,65536);req(sha(b)==pin,'approved class-list pin');lines=b.decode('ascii').splitlines();req(lines==sorted(set(lines))and len(lines)==82 and all(class_allowed(x)for x in lines),'exact82 sorted approved class-list');return set(lines)

def previous(oldapk,oldcore):
 ar,a=old.archive(oldapk,16*1024*1024,1466983,old.APK_SHA);cr,c=old.archive(oldcore,32*1024*1024,1428057,old.CORE_SHA)
 req(set(a.namelist())==p.APK_SET and a.read(p.NATIVE)==c.read(p.NATIVE)and sha(a.read(p.NATIVE))==old.ELF_SHA,'prior exact APK/Core/native')
 d=p.dex(a.read('classes.dex'));e=p.elf(a.read(p.NATIVE));req(len(d['classes'])==535 and len(d['native'])==74 and e['exports']==set(d['native']),'prior exact DEX/ELF')
 return a,c,d,e

INGRESS_PINS={'src/schema.mjs':'7ca24eec8032aeaf59233c95130785e2acb39c9491f0be1c442f1e5880911597','src/worker.mjs':'c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc'}
def ingress_unchanged(repo=None,commit=None):
 # Verify reviewed released-only source, never implement candidate ingress.
 # Worker request tests are independent. Exact committed source if provided.
 for rel,pin in INGRESS_PINS.items():
  req(sha(p.read(N/'native-preview-telemetry'/rel,512*1024))==pin,'reviewed released0.22-only ingress unchanged')
  if commit is not None:req(sha(p.git(repo,'show',commit+':native-evaluation/native-preview-telemetry/'+rel))==pin,'committed candidate ingress unchanged')

def prep(a):
 apk,core,d,e=previous(a.old_apk,a.old_core)
 req(a.native_a.resolve()!=a.native_b.resolve()and not os.path.samefile(a.native_a,a.native_b),'distinct actual A/B native files')
 q=p.read(a.native_a,4*1024*1024);r=p.read(a.native_b,4*1024*1024);req(q==r,'actual already-built A/B bytes same')
 native=exact_elf_contract(q,d,e);total=verify_closure(core,from_dir(a.source_dir));binder_source(p.read(a.binder,65536))
 ingress_unchanged()
 return {'status':'ok','scope':'source_and_existing_native_candidate_only_not_apk','old_apk_sha256':old.APK_SHA,'old_core_sha256':old.CORE_SHA,'old_classes':535,'old_jni':74,'new_jni':26,'native_jni':len(native['exports']),'native_sha256':NATIVE_SHA,'native_bytes':len(q),'pt_load_16k':native['loads'],'native_source_count':272,'native_unchanged_sources':245,'native_changed_sources':2,'native_added_sources':25,'native_source_text_bytes':total,'candidate_binder_sha256':sha(expected_binder()),'worker_release_gate_unchanged':True,'physical_install_tested':False}

def actual_apk(a):
 # Only use when actual signed candidate is available and exact SHA approved.
 apk,core,d,e=previous(a.old_apk,a.old_core);ingress_unchanged()
 req(re.fullmatch('[0-9a-f]{64}',a.apk_sha or '')is not None,'exact approved signed APK SHA required')
 raw,z=old.archive(a.apk,16*1024*1024,None,a.apk_sha)
 req(set(z.namelist())==set(apk.namelist())==p.APK_SET,'single DSO/single DEX/eight exact members')
 for n in p.APK_SET:
  if n.startswith('assets/license/'):req(z.read(n)==apk.read(n),'prior licenses unchanged')
 p.signature_and_alignment(a.old_apk,a.tools);p.signature_and_alignment(a.apk,a.tools)
 req(sha(p.read(a.old_apk,16*1024*1024))==old.APK_SHA and sha(p.read(a.apk,16*1024*1024))==a.apk_sha,'exact closed signed artifact bytes after official tools')
 off=p.local_native_align(raw,z);activities=manifest_pair(apk.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'))
 new=p.dex(z.read('classes.dex'));added=dex_contract(d,new,reviewed_classlist(a.approved_classes,a.approved_classes_sha))
 e2=exact_elf_contract(z.read(p.NATIVE),d,e)
 source_manifest_pair(p.git(a.repo,'show',old.LOCAL+':native-evaluation/voxel-opt/android/AndroidManifest.xml'),p.read(a.manifest,65536));binder_source(p.read(a.binder,65536))
 return {'status':'ok','scope':'actual_signed_candidate_not_phone_or_remote_release','apk_sha256':sha(raw),'apk_bytes':len(raw),'version':'0.23.0','version_code':23,'activities':activities,'exported_activities':1,'permissions':0,'signer_sha256':p.SIGNER,'min_sdk':29,'target_sdk':35,'native_sha256':NATIVE_SHA,'native_jni':len(e2['exports']),'old_native_prototypes_unchanged':74,'new_prototypes':26,'native_data_offset':off,'pt_load_16k':e2['loads'],'prior_classes_retained':535,'new_classes':len(added),'total_classes':len(new['classes']),'physical_install_tested':False}

def actual_core(a):
 # Full release verification is separate from source-only prep, and cannot
 # run until root supplies explicit actual signed APK/Core, reviewed source
 # commits and independent final A/B extraction outputs.
 apk_result=actual_apk(a);oldapk,oldcore,d,e=previous(a.old_apk,a.old_core)
 req(re.fullmatch('[0-9a-f]{64}',a.core_sha)is not None,'exact approved Core SHA required')
 raw,z=old.archive(a.core,32*1024*1024,None,a.core_sha)
 _,apk=old.archive(a.apk,16*1024*1024,None,a.apk_sha)
 sources={n for n in z.namelist()if n.startswith('source/')};req(len(sources)==272 and set(z.namelist())==sources|p.CORE_META,'exact Core source+8 meta entries')
 for i in z.infolist():req(i.date_time==(1980,1,1,0,0,0)and i.compress_type==zipfile.ZIP_DEFLATED and stat.S_ISREG(i.external_attr>>16),'deterministic Core regular member')
 records={n[7:]:(z.read(n),z.getinfo(n).external_attr>>16&0o777)for n in sources};total=verify_closure(oldcore,records)
 req(z.read(p.NATIVE)==apk.read(p.NATIVE)and z.read(p.TYPED)==oldcore.read(p.TYPED)and sha(z.read(p.TYPED))==p.OLD_TYPED,'Core exact shipped native and old typed-control ABI')
 req(len(p.elf(z.read(p.TYPED))['exports'])==24,'prior typed ABI24')
 for n in p.CORE_META-{'README.txt','manifest.json',p.NATIVE,p.TYPED}:req(z.read(n)==oldcore.read(n),'old typed header and licenses exact')
 req(z.read('include/typed_core.h')==z.read('source/native-evaluation/typed-core-api/typed_core.h'),'exact typed header/source')
 req(all(re.fullmatch('[0-9a-f]{40}',x)is not None for x in (a.source_commit,a.remote_commit,a.tree)),'exact source Git IDs')
 req(p.git(a.repo,'rev-parse',a.source_commit+'^{tree}').decode().strip()==a.tree,'exact local source commit tree');ingress_unchanged(a.repo,a.source_commit)
 req(a.remote_repo.resolve()!=a.repo.resolve()and p.git(a.remote_repo,'rev-parse','--is-bare-repository').decode().strip()=='true','independent bare remote provenance')
 req(p.git(a.remote_repo,'rev-parse','FETCH_HEAD').decode().strip()==a.remote_commit and p.git(a.remote_repo,'rev-parse','FETCH_HEAD^{tree}').decode().strip()==a.tree,'actual fetched remote commit/tree')
 fetched=p.read(a.remote_repo/'FETCH_HEAD',4096).decode('ascii').splitlines()
 req(len(fetched)==1 and fetched[0] in [a.remote_commit+"\t\t'"+a.remote_commit+"' of "+url for url in ('https://github.com/wenjinglabs/opencore','https://github.com/wenjinglabs/opencore.git')],'actual read-only public fetch proof record')
 entries=p.git(a.repo,'ls-tree','-r','-z',a.source_commit,'--','native-evaluation').split(b'\0');blobs={}
 for rec in entries:
  if rec:
   meta,name=rec.split(b'\t',1);mode,kind,oid=meta.split();blobs[name.decode()]=(mode,kind,oid.decode())
 for name,(data,mode) in records.items():
  m,k,oid=blobs[name];req(k==b'blob'and m==(b'100644'if mode==0o644 else b'100755')and hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()==oid,'exact committed native source blob/mode')
 committed_manifest=p.git(a.repo,'show',a.source_commit+':native-evaluation/voxel-opt/android/AndroidManifest.xml');committed_binder=p.git(a.repo,'show',a.source_commit+':native-evaluation/voxel-opt/android/src/io/opencore/voxelpreview/EditableScene3DPreview.java')
 req(committed_manifest==p.read(a.manifest,65536)and committed_binder==p.read(a.binder,65536),'artifact manifest/binder source exact from committed source')
 m=p.loads(z.read('manifest.json'));oldm=p.loads(oldcore.read('manifest.json'));expect=dict(oldm,version='0.23.0',apk_sha256=a.apk_sha,preview_lib_sha256=NATIVE_SHA,source_remote_commit=a.remote_commit,source_tree=a.tree)
 req(exact_types(m,expect),'Core exact release metadata, no new claims')
 rebuild=p.rebuilds(a.rebuild_dir,sources,z,z.read(p.NATIVE))
 return dict(apk_result,scope='actual_signed_candidate_and_core_source_audit_not_phone',core_sha256=sha(raw),core_bytes=len(raw),core_source_count=len(sources),core_source_text_bytes=total,typed_abi=24,source_local_commit=a.source_commit,source_remote_commit=a.remote_commit,source_tree=a.tree,canonical_rebuilds=rebuild)

def main():
 parser=argparse.ArgumentParser(description=__doc__);ss=parser.add_subparsers(dest='mode',required=True)
 for mode in ('prep','apk','core'):
  sub=ss.add_parser(mode)
  for name in ('old-apk','old-core','binder'):sub.add_argument('--'+name,type=Path,required=True)
  if mode=='prep':
   for name in ('native-a','native-b','source-dir'):sub.add_argument('--'+name,type=Path,required=True)
  else:
   for name in ('apk','tools','approved-classes','repo','manifest'):sub.add_argument('--'+name,type=Path,required=True)
   for name in ('apk-sha','approved-classes-sha'):sub.add_argument('--'+name,required=True)
   if mode=='core':
    for name in ('core','rebuild-dir','remote-repo'):sub.add_argument('--'+name,type=Path,required=True)
    for name in ('core-sha','source-commit','remote-commit','tree'):sub.add_argument('--'+name,required=True)
 a=parser.parse_args()
 try:print(json.dumps(prep(a)if a.mode=='prep'else actual_apk(a)if a.mode=='apk'else actual_core(a),indent=2,sort_keys=True))
 except (ValueError,TypeError,KeyError,IndexError,UnicodeError,OSError,struct.error,zipfile.BadZipFile,ET.ParseError,subprocess.SubprocessError)as e:print('0.23 candidate gate rejected: '+type(e).__name__+': '+str(e),file=sys.stderr);return 2
 return 0
if __name__=='__main__':sys.exit(main())
