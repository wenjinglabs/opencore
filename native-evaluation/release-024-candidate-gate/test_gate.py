#!/usr/bin/env python3
import argparse,copy,hashlib,io,json,stat,struct,tempfile,unittest,zipfile
from pathlib import Path
import gate
class QA(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.apk,cls.core,cls.old,cls.elf=gate.previous(args.old_apk,args.old_core);cls.dex_bytes=args.dex.read_bytes();cls.d=gate.p.dex(cls.dex_bytes)
  cls.old_manifest=gate.p.axml(cls.apk.read('AndroidManifest.xml'))
  with zipfile.ZipFile(args.manifest_apk)as z:cls.man=gate.p.axml(z.read('AndroidManifest.xml'))
  cls.review=gate.N/'release-024-class-allowlist';cls.add=gate.classlist(cls.review/'approved-added-dex-classes.txt',gate.APPROVED_ADD_SHA);cls.remove=gate.classlist(cls.review/'approved-removed-dex-classes.txt',gate.APPROVED_REMOVE_SHA,True)
 def reject(self,f,*x):
  with self.assertRaises((ValueError,KeyError,TypeError,IndexError,UnicodeError,struct.error)):f(*x)
 def test_actual_independent_dex_manifest(self):
  self.assertEqual(gate.sha(self.dex_bytes),gate.APPROVED_DEX_SHA);self.assertEqual(len(self.dex_bytes),692564)
  a,r=gate.dex_contract(self.old,self.d,self.add,self.remove);self.assertEqual((len(self.old['classes']),len(self.d['classes']),len(a),len(r)),(617,642,25,0))
  self.assertEqual(gate.manifest_nodes(self.old_manifest,self.man),8);self.assertEqual(self.old['native'],self.d['native'])
 def test_typed_manifest_hostile(self):
  ns=gate.ANDROID
  for which,key,value in [('root',(ns,'versionCode'),25),('root',(ns,'versionName'),'0.24'),('app',(ns,'allowBackup'),True),('app',(ns,'usesCleartextTraffic'),True),('sdk',(ns,'minSdkVersion'),28),('sdk',(ns,'targetSdkVersion'),36),('new',(ns,'exported'),True),('new',(ns,'exported'),0),('new',(ns,'configChanges'),0),('new',(ns,'launchMode'),2),('new',(ns,'process'),':other'),('launcher',(ns,'exported'),False)]:
   with self.subTest(which=which,key=key,value=value):
    t=copy.deepcopy(self.man);nodes={x[0][1]:x for x in t[2]};q={'root':t,'app':nodes['application'],'sdk':nodes['uses-sdk'],'new':nodes['application'][2][-1],'launcher':nodes['application'][2][0]}[which];q[1][key]=value;self.reject(gate.manifest_nodes,self.old_manifest,t)
  for kind in ('uses-permission','provider','activity','service','receiver'):
   t=copy.deepcopy(self.man);t[2].append(((None,kind),{},[]));self.reject(gate.manifest_nodes,self.old_manifest,t)
 def test_actual_binary_hostile_manifest(self):
  for path in args.bad_manifest:
   with zipfile.ZipFile(path)as z:self.reject(gate.manifest_pair,self.apk.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'))
 def test_dex_hostile(self):
  for klass in ('Lio/opencore/voxelpreview/EditableScene3DManualActivity$Unexpected;','Lio/opencore/voxelpreview/EditableScene3DInteractiveTicker$HostTest;','Lio/opencore/voxelpreview/OwnedRouteDiagnostics;','Lio/opencore/voxelpreview/PhoneProcessBoundary;','Lio/opencore/voxelpreview/NativeColdOwner;','Lother/unreviewed/Class;'):
   x=copy.deepcopy(self.d);x['classes'].add(klass);self.reject(gate.dex_contract,self.old,x,self.add,self.remove)
  for name in (next(iter(self.old['classes'])),next(iter(self.add))):
   x=copy.deepcopy(self.d);x['classes'].remove(name);self.reject(gate.dex_contract,self.old,x,self.add,self.remove)
  method=next(iter(self.old['native']))
  for change in ('remove','prototype','add'):
   x=copy.deepcopy(self.d)
   if change=='remove':x['native'].pop(method)
   elif change=='prototype':x['native'][method]='()V'
   else:x['native']['Java_io_opencore_voxelpreview_Test_nativeProbe']='()V'
   self.reject(gate.dex_contract,self.old,x,self.add,self.remove)
  b=bytearray(self.dex_bytes);b[-2]^=1;self.reject(gate.p.dex,bytes(b))
 def test_exact_approval_pins(self):
  add=self.review/'approved-added-dex-classes.txt';remove=self.review/'approved-removed-dex-classes.txt';self.reject(gate.classlist,add,'0'*64)
  with tempfile.TemporaryDirectory()as d:
   f=Path(d)/'fake.txt';f.write_text(add.read_text()+'Lio/opencore/voxelpreview/EditableScene3DInteractiveTicker$Different;\n');self.reject(gate.classlist,f,gate.sha(f.read_bytes()));f.write_text('Lio/opencore/voxelpreview/EditableScene3DManualActivity$1;\n');self.reject(gate.classlist,f,gate.sha(f.read_bytes()),True)
  self.assertEqual(gate.classlist(remove,gate.APPROVED_REMOVE_SHA,True),set())
 def test_core_same_exact_bytes(self):
  lib=self.apk.read(gate.p.NATIVE);_,n=gate.core_contract(self.core,self.core,lib);self.assertEqual(n,1807149)
  readme=self.core.read('README.txt');gate.core_readme_pair(readme,readme.replace(b'OpenCore native core 0.23.0;',b'OpenCore native core 0.24.0;'));self.reject(gate.core_readme_pair,readme,readme+b'fake phone FPS\n')
  src=next(n for n in self.core.namelist()if n.startswith('source/'))
  for mut in ('source','mode','extra','native','typed'):
   buf=io.BytesIO()
   with zipfile.ZipFile(buf,'w')as z:
    for i in self.core.infolist():
     d=self.core.read(i);j=copy.copy(i)
     if mut=='source'and i.filename==src:d+=b'\n'
     if mut=='mode'and i.filename==src:j.external_attr=((0o100755 if i.external_attr>>16==0o100644 else 0o100644)<<16)
     if mut=='native'and i.filename==gate.p.NATIVE:d=d[:-1]+bytes([d[-1]^1])
     if mut=='typed'and i.filename==gate.p.TYPED:d=d[:-1]+bytes([d[-1]^1])
     z.writestr(j,d)
    if mut=='extra':z.writestr('source/unreviewed.txt',b'bad')
   with zipfile.ZipFile(io.BytesIO(buf.getvalue()))as z:self.reject(gate.core_contract,self.core,z,lib)
 def test_worker_unchanged_stage(self):
  gate.ingress_unchanged(args.stage/'native-evaluation/native-preview-telemetry')
  with tempfile.TemporaryDirectory()as d:
   root=Path(d)
   for n in gate.INGRESS:
    f=root/n;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes((args.stage/'native-evaluation/native-preview-telemetry'/n).read_bytes())
   f=root/'src/schema.mjs';f.write_text(f.read_text().replace("'0.23.0'].includes(","'0.23.0','0.24.0'].includes(",1));self.reject(gate.ingress_unchanged,root)
if __name__=='__main__':
 p=argparse.ArgumentParser()
 for n in ('old-apk','old-core','dex','manifest-apk','stage'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--bad-manifest',type=Path,action='append',required=True);args=p.parse_args();unittest.main(argv=[__file__],verbosity=2)
