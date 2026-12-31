#!/usr/bin/env python3
import argparse,copy,hashlib,json,struct,tempfile,unittest,zipfile
from pathlib import Path
import gate
class Gate(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.a,cls.c,cls.d,cls.e=gate.previous(args.old_apk,args.old_core)
  cls.native=args.native.read_bytes();cls.fixture=args.fixtures
  cls.before=gate.p.axml(cls.a.read('AndroidManifest.xml'))
  cls.good=gate.p.axml(zipfile.ZipFile(cls.fixture/'valid'/'manifest.apk').read('AndroidManifest.xml'))
  cls.binder=gate.p.dex((cls.fixture/'binder-good'/'dex'/'classes.dex').read_bytes())
 def bad(self,fn,*a):
  with self.assertRaises((ValueError,TypeError,KeyError,IndexError,UnicodeError,struct.error)):fn(*a)
 def test_actual_native_and_binder(self):
  self.assertEqual(gate.exact_elf_contract(self.native,self.d,self.e)['exports'],set(self.d['native'])|set(gate.NEW_NATIVE))
  self.assertEqual(self.binder['native'],gate.NEW_NATIVE)
  gate.binder_source((self.fixture/'binder-good'/'EditableScene3DPreview.java').read_bytes())
  self.bad(gate.binder_source,(self.fixture/'binder-bad-loader'/'EditableScene3DPreview.java').read_bytes())
  self.bad(gate.binder_source,(self.fixture/'binder-bad-proto'/'EditableScene3DPreview.java').read_bytes())
 def test_actual_binary_manifest(self):
  self.assertEqual(gate.manifest_nodes(self.before,self.good),8)
  for n in ('exported','permission'):
   with self.subTest(n=n):self.bad(gate.manifest_pair,self.a.read('AndroidManifest.xml'),zipfile.ZipFile(self.fixture/n/'manifest.apk').read('AndroidManifest.xml'))
 def test_hostile_typed_manifest(self):
  ns=gate.ANDROID
  for selector,key,value in [('root',(ns,'versionCode'),24),('root',(ns,'versionName'),'0.23.1'),('sdk',(ns,'minSdkVersion'),28),('sdk',(ns,'targetSdkVersion'),36),('app',(ns,'allowBackup'),True),('app',(ns,'usesCleartextTraffic'),True),('app',(ns,'debuggable'),True),('activity',(ns,'exported'),0),('activity',(ns,'exported'),True),('activity',(ns,'launchMode'),2),('activity',(ns,'configChanges'),0),('activity',(ns,'configChanges'),0x4a1),('activity',(ns,'process'),':other'),('activity',(ns,'permission'),'private'),('launcher',(ns,'exported'),False)]:
   with self.subTest(selector=selector,key=key,value=value):
    g=copy.deepcopy(self.good);nodes={x[0][1]:x for x in g[2]};x={'root':g,'sdk':nodes['uses-sdk'],'app':nodes['application'],'activity':nodes['application'][2][-1],'launcher':nodes['application'][2][0]}[selector];x[1][key]=value;self.bad(gate.manifest_nodes,self.before,g)
  for kind in ('service','receiver','provider','activity-alias','activity'):
   g=copy.deepcopy(self.good);app=next(x for x in g[2]if x[0][1]=='application');app[2].append(((None,kind),{},[]));self.bad(gate.manifest_nodes,self.before,g)
 def combination(self,x):return {'classes':self.d['classes']|x['classes'],'native':dict(self.d['native'],**x['native'])}
 def test_dex_binder_contract(self):
  expected=self.combination(self.binder);self.assertEqual(len(gate.dex_contract(self.d,expected,full=False)),1)
  # Full artifact gate refuses incomplete candidate even if namespace and ABI
  # match; explicit full reviewed additions missing, no wildcard fallback.
  self.bad(gate.dex_contract,self.d,expected,{'Lio/opencore/voxelpreview/EditableScene3DPreview;'})
  # Authored full class-name schema fixture with exactly reviewed12 roots,
  # not a claim of compiled candidate bytecode or final signed APK.
  additions={'Lio/opencore/voxelpreview/'+x+';'for x in gate.NEW_ROOTS}|{'Lio/opencore/voxelpreview/EditableScene3DManualActivity$1;'}
  full={'classes':self.d['classes']|additions,'native':dict(self.d['native'],**gate.NEW_NATIVE)}
  self.assertEqual(set(gate.dex_contract(self.d,full,additions)),additions)
  self.bad(gate.dex_contract,self.d,full,additions-{'Lio/opencore/voxelpreview/EditableScene3DForm;'})
  wrong=copy.deepcopy(full);wrong['classes'].remove('Lio/opencore/voxelpreview/EditableScene3DManualIntent;');self.bad(gate.dex_contract,self.d,wrong,wrong['classes']-self.d['classes'])
  bad=gate.p.dex((self.fixture/'binder-bad-proto'/'dex'/'classes.dex').read_bytes());self.bad(gate.dex_contract,self.d,self.combination(bad),None,False)
  helper=gate.p.dex((self.fixture/'binder-good'/'helper-dex'/'classes.dex').read_bytes());self.bad(gate.dex_contract,self.d,self.combination(helper),None,False)
  for mutator in (lambda e:e['native'].pop(next(iter(self.d['native']))),lambda e:e['native'].__setitem__(next(iter(self.d['native'])),'()V'),lambda e:e['classes'].remove(next(iter(self.d['classes']))),lambda e:e['native'].__setitem__('Java_io_example_Test_nativeProbe','()V')):
   m=copy.deepcopy(expected);mutator(m);self.bad(gate.dex_contract,self.d,m,None,False)
  for klass in ('Lio/opencore/voxelpreview/OwnedRouteDiagnostics;','Lio/opencore/voxelpreview/EditableScene3DRoute$Fake;','Lio/opencore/voxelpreview/Scene3DHostEgl;','Lio/opencore/voxelpreview/EditableScene3DPreviewHostTest;','Lcom/example/Added;'):
   m=copy.deepcopy(expected);m['classes'].add(klass);self.bad(gate.dex_contract,self.d,m,None,False)
 def test_exact_final_classlist_pin(self):
  f=Path(__file__).resolve().parent/'results'/'approved-added-dex-classes.txt';approved=gate.reviewed_classlist(f,gate.APPROVED_CLASSES_SHA);self.assertEqual(len(approved),82)
  self.bad(gate.reviewed_classlist,f,'0'*64)
  with tempfile.TemporaryDirectory() as t:
   q=Path(t)/'new.txt';lines=f.read_text().splitlines();q.write_text('\n'.join(lines[:-1])+'\n');self.bad(gate.reviewed_classlist,q,gate.APPROVED_CLASSES_SHA)
   # Rehashing a malicious but allowed root name cannot mint approval.
   q.write_text('\n'.join(sorted(set(lines)|{'Lio/opencore/voxelpreview/EditableScene3DRoute$Unexpected;'}))+'\n');self.bad(gate.reviewed_classlist,q,gate.sha(q.read_bytes()))
 def test_symbol_and_segment(self):
  actual=gate.p.elf(self.native);gate.verify_elf_sets(actual,self.d,self.e)
  for removed,added in [(next(iter(gate.NEW_NATIVE)),None),(next(iter(self.d['native'])),None),(None,'Java_io_opencore_voxelpreview_EditableScene3DPreview_nativeHostHelper')]:
   e=copy.deepcopy(actual)
   if removed:e['exports'].remove(removed)
   if added:e['exports'].add(added)
   self.bad(gate.verify_elf_sets,e,self.d,self.e)
  # Real ELF p_align mutation, parse independently; exact pin rejects too.
  raw=bytearray(self.native);phoff=struct.unpack_from('<Q',raw,32)[0];phnum=struct.unpack_from('<H',raw,56)[0]
  i=next(i for i in range(phnum)if struct.unpack_from('<I',raw,phoff+i*56)[0]==1);struct.pack_into('<Q',raw,phoff+i*56+48,4096)
  self.bad(gate.p.elf,bytes(raw));self.bad(gate.exact_elf_contract,bytes(raw),self.d,self.e)
 def test_closure_hostile(self):
  rows=gate.from_dir(args.source_dir);self.assertEqual(gate.verify_closure(self.c,rows),1807149)
  oldnext=next(k for k in rows if k not in gate.source_pins()[0]and k not in gate.source_pins()[1]);
  for action in ('missing','changed','mode','extra'):
   t=dict(rows);b,m=t[oldnext]
   if action=='missing':t.pop(oldnext)
   elif action=='changed':t[oldnext]=(b+b'\n',m)
   elif action=='mode':t[oldnext]=(b,0o755 if m==0o644 else 0o644)
   else:t['unreviewed.rs']=(b'fn x(){}',0o644)
   self.bad(gate.verify_closure,self.c,t)
if __name__=='__main__':
 p=argparse.ArgumentParser()
 for k in ('old-apk','old-core','native','source-dir','fixtures'):p.add_argument('--'+k,type=Path,required=True)
 args=p.parse_args();unittest.main(argv=[__file__],verbosity=2)
