#!/usr/bin/env python3
"""Manifest-only AAPT2 probe + exact hostile shape tests. No real APK build/sign."""
import argparse,copy,hashlib,json,shutil,tempfile,types,unittest,zipfile
from pathlib import Path
import gate as g
A=g.A;X=g.X
def xml_bytes(r):
 g.ET.register_namespace('android',A)
 return g.ET.tostring(r,encoding='utf-8',xml_declaration=True)
def app(r):return r.find('application')
def old_np(ctx):return g.p.axml(ctx.old.read('AndroidManifest.xml'))
def app_np(r):return next(x for x in r[2]if x[0]==(None,'application'))
class TestGate(unittest.TestCase):
 def setUp(self):
  self.base=g.expected_source(self.old_manifest);self.proposed=xml_bytes(self.base);self.next=g.next_manifest(self.old_manifest,self.proposed)
 def test_stage_manifest_contract(self):
  self.assertEqual(self.next,(Path(__file__).resolve().parent/'next-manifest.provisional.xml').read_bytes())
  r=g.xml(self.next);self.assertEqual(r.get('package'),g.NEXT);self.assertEqual(r.get(X+'versionCode'),'25')
  self.assertEqual(app(r).get(X+'name'),g.OLD+'.VoxelApplication')
  self.assertEqual(app(r).get(X+'label'),g.LABEL)
  self.assertEqual(len(app(r)),9);self.assertTrue(all(x.get(X+'name').startswith(g.OLD+'.') for x in app(r)))
  self.assertEqual([x.get(X+'name')for x in app(r)if x.get(X+'exported')=='true'],[g.OLD+'.LauncherActivity'])
  self.assertEqual(g.sha(self.old_manifest),g.OLDMAN)
 def test_source_hostile(self):
  cases=[]
  def mutate(fn):
   r=copy.deepcopy(self.base);fn(r);cases.append(xml_bytes(r))
  mutate(lambda r:r.set('package',g.NEXT));mutate(lambda r:r.set('package','io.opencore.voxelpreview.fake'))
  mutate(lambda r:r.set(X+'versionCode','24'));mutate(lambda r:r.set(X+'versionName','0.25.0-test'))
  mutate(lambda r:r.set(X+'sharedUserId',g.OLD));mutate(lambda r:r.set(X+'installLocation','preferExternal'))
  mutate(lambda r:g.ET.SubElement(r,'uses-permission',{X+'name':'android.permission.INTERNET'}))
  mutate(lambda r:g.ET.SubElement(r,'queries'));mutate(lambda r:app(r).set(X+'allowBackup','true'))
  mutate(lambda r:app(r).set(X+'usesCleartextTraffic','true'));mutate(lambda r:app(r).set(X+'debuggable','true'))
  mutate(lambda r:app(r).set(X+'testOnly','true'));mutate(lambda r:app(r).set(X+'name',g.NEXT+'.VoxelApplication'))
  mutate(lambda r:app(r).set(X+'process',g.OLD));mutate(lambda r:app(r).set(X+'taskAffinity',g.OLD))
  mutate(lambda r:app(r).set(X+'label','not next'))
  mutate(lambda r:g.ET.SubElement(app(r),'provider',{X+'name':'.Secret',X+'authorities':g.OLD}))
  mutate(lambda r:g.ET.SubElement(app(r),'service',{X+'name':'.Sync'}))
  mutate(lambda r:g.ET.SubElement(app(r),'receiver',{X+'name':'.Update'}))
  mutate(lambda r:g.ET.SubElement(app(r),'activity-alias',{X+'name':'.Legacy'}))
  mutate(lambda r:app(r)[-1].set(X+'exported','true'));mutate(lambda r:app(r)[-1].set(X+'launchMode','singleTask'))
  mutate(lambda r:app(r)[-1].set(X+'configChanges','orientation'))
  mutate(lambda r:app(r)[-1].set(X+'name','.ColdOwnerBenchmarkActivity'))
  mutate(lambda r:app(r)[-1].set(X+'name',g.NEXT+'.'+g.FINITE))
  mutate(lambda r:g.ET.SubElement(app(r)[-1],'intent-filter'));mutate(lambda r:g.ET.SubElement(app(r),'activity',{X+'name':'.Extra'}))
  mutate(lambda r:app(r)[-1].set(X+'screenOrientation','sensorLandscape'))
  mutate(lambda r:app(r)[-1].set(X+'permission','android.permission.INTERNET'))
  mutate(lambda r:app(r)[-1].set(X+'taskAffinity',g.OLD))
  mutate(lambda r:app(r)[-1].set(X+'process',g.OLD))
  mutate(lambda r:app(r).remove(app(r)[0]));mutate(lambda r:app(r)[0].set(X+'exported','false'))
  mutate(lambda r:app(r)[0][0][0].set(X+'name','android.intent.action.VIEW'))
  mutate(lambda r:app(r)[0].set(X+'name','.LauncherActivity2'))
  cases.append(b'<!DOCTYPE manifest [<!ENTITY x "bad">]>'+self.proposed)
  cases.append(self.proposed+b'<bad/>');cases.append(b'\x00')
  for n,b in enumerate(cases):
   with self.subTest(n=n):
    with self.assertRaises((ValueError,g.ET.ParseError)):g.next_manifest(self.old_manifest,b)
  self.assertEqual(len(cases),38)
 def test_actual_binary_manifest_only(self):
  # AAPT2 links *manifest/resources only* in private temp; no code/native/sign.
  # Authoritative typed AXML compared with exact prior signed APK parser.
  with tempfile.TemporaryDirectory() as d:
   t=Path(d);m=t/'AndroidManifest.xml';m.write_bytes(self.next);a=t/'manifest-only-probe.zip'
   g.p.cmd(self.tools/'aapt2','link','-I',self.jar,'--manifest',m,'-o',a)
   with zipfile.ZipFile(a)as z:
    self.assertEqual(set(z.namelist()),{'AndroidManifest.xml','resources.arsc'})
    b=z.read('AndroidManifest.xml');self.assertEqual(g.binary_manifest(self.old.read('AndroidManifest.xml'),b),9)
    type(self).binary_proof={'manifest_axml_bytes':len(b),'manifest_axml_sha256':g.sha(b),'manifest_source_sha256':g.sha(self.next)}
   self.assertEqual(g.p.cmd(self.tools/'aapt2','dump','permissions',a).decode().strip(),'package: '+g.NEXT)
   badging=g.p.cmd(self.tools/'aapt2','dump','badging',a).decode();self.assertIn("package: name='"+g.NEXT+"' versionCode='25' versionName='0.25.0'",badging)
   self.assertIn("application: label='"+g.LABEL+"'",badging)
   self.assertIn("launchable-activity: name='"+g.OLD+".LauncherActivity'",badging)
 def test_actual_binary_reject_wrong_id_namespace_permissions(self):
  # AAPT2 links three manifest-only mutation probes; independent binary
  # comparison catches cases Android tooling itself may validly compile.
  for i,change in enumerate((lambda r:r.set('package',g.OLD),
                   lambda r:app(r).set(X+'name','.VoxelApplication'),
                   lambda r:g.ET.SubElement(r,'uses-permission',{X+'name':'android.permission.INTERNET'}))):
   r=g.xml(self.next);change(r)
   with tempfile.TemporaryDirectory()as d:
    t=Path(d);m=t/'AndroidManifest.xml';m.write_bytes(xml_bytes(r));a=t/'manifest-only-probe.zip'
    g.p.cmd(self.tools/'aapt2','link','-I',self.jar,'--manifest',m,'-o',a)
    with zipfile.ZipFile(a)as z:
     with self.assertRaises(ValueError):g.binary_manifest(self.old.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'))
 def test_typed_hostiles(self):
  expected=g.axml_expected(old_np(self));self.assertTrue(g.exact(expected,copy.deepcopy(expected)))
  # Strongly typed bool/integer check and full recursive comparison.
  changes=[lambda r:r[1].update({(None,'package'):g.OLD}),
           lambda r:r[1].update({(A,'versionCode'):True}),
           lambda r:app_np(r)[1].update({(A,'allowBackup'):0}),
           lambda r:app_np(r)[1].update({(A,'name'):'.VoxelApplication'}),
           lambda r:app_np(r)[2][-1][1].update({(A,'name'):g.NEXT+'.'+g.FINITE}),
           lambda r:app_np(r)[2][-1][1].update({(A,'exported'):1}),
           lambda r:app_np(r)[2][-1][1].update({(A,'configChanges'):0}),
           lambda r:app_np(r)[2].append(copy.deepcopy(app_np(r)[2][-1])),
           lambda r:r[2].append(((None,'uses-permission'),{(A,'name'):'android.permission.INTERNET'},[])),
           lambda r:app_np(r)[1].update({(A,'allowBackup'):True}),
           lambda r:app_np(r)[1].update({(A,'taskAffinity'):g.OLD})]
  for n,fn in enumerate(changes):
   q=copy.deepcopy(expected);fn(q)
   with self.subTest(n=n):self.assertFalse(g.exact(q,expected))
 def test_signer_policy_model(self):
  # Pure strings, not signing or an actual verified candidate.
  c='1'*64;k='2'*64
  def fixture(c,k):return 'Verified using v3 scheme (APK Signature Scheme v3): true\nNumber of signers: 1\nSigner #1 certificate SHA-256 digest: '+c+'\nSigner #1 public key SHA-256 digest: '+k+'\n'
  g.signer_values(fixture(c,k),c,k)
  for a,b,s in [(g.p.SIGNER,k,fixture(g.p.SIGNER,k)),(c,g.p.PUBKEY,fixture(c,g.p.PUBKEY)),(c,k,fixture(g.p.SIGNER,k)),(c,k,fixture(c,g.p.PUBKEY)),(c,k,fixture(c,k).replace('true','false')),(c,k,fixture(c,k).replace('signers: 1','signers: 2')),(c,k,fixture(c,k)+fixture(c,k)),('',k,fixture('',k))]:
   with self.subTest(cert=a,pub=b):
    with self.assertRaises(ValueError):g.signer_values(s,a,b)
 def test_finite_binder_and_native_prototypes(self):
  # Validate exact independently generated production binder bytes, synthesize
  # a small DEX with actual class; no full UI or runnable app.
  self.assertEqual(g.sha(self.binder.read_bytes()),g.BINDER)
  with tempfile.TemporaryDirectory()as d:
   t=Path(d);c=t/'classes';c.mkdir()
   g.p.cmd(self.javac,'-source','8','-target','8','-encoding','UTF-8','-classpath',self.jar,'-d',c,self.binder)
   g.p.cmd(self.tools/'d8','--release','--min-api','29','--lib',self.jar,'--output',t,*sorted(c.rglob('*.class')))
   dex=g.p.dex((t/'classes.dex').read_bytes())
   self.assertEqual(dex['native'],g.NEW_NATIVE);self.assertEqual(dex['classes'],{'Lio/opencore/voxelpreview/FiniteScene3DPreview;'})
  self.assertEqual(len(g.NEW_NATIVE),26)
  self.assertEqual(len(self.old_dex['native']),100);self.assertFalse(set(g.NEW_NATIVE)&set(self.old_dex['native']))
 def test_actual_native_closure_and_errors(self):
  symbols=g.closure(self.native_stage,self.old_core)
  self.assertEqual(len(symbols),126)
  raw=g.native_proof(self.native,self.old_dex,self.old_elf,symbols)
  self.assertEqual(len(raw),g.NATIVE_SIZE)
  with self.assertRaises(ValueError):g.dual_rebuild(self.native,self.native)
  with tempfile.TemporaryDirectory()as d:
   t=Path(d)/'stage';shutil.copytree(self.native_stage,t,symlinks=True)
   any_source=t/'native-evaluation/cold-section-codec/codec.rs'
   original=any_source.read_bytes()
   mode=any_source.stat().st_mode&0o777;any_source.chmod(0o755 if mode==0o644 else 0o644)
   with self.assertRaises(ValueError):g.closure(t,self.old_core)
   any_source.chmod(mode);any_source.write_bytes(original+b'\n')
   with self.assertRaises(ValueError):g.closure(t,self.old_core)
   any_source.write_bytes(original)
   extra=t/'native-evaluation/extra-test-file.rs';extra.write_text('unreviewed')
   with self.assertRaises(ValueError):g.closure(t,self.old_core)
   extra.unlink();any_source.unlink();any_source.symlink_to(self.native_stage/'native-evaluation/cold-section-codec/codec.rs')
   with self.assertRaises(ValueError):g.closure(t,self.old_core)
  with self.assertRaises(ValueError):g.assemble_unsigned(types.SimpleNamespace(authorize_unsigned_build=False))
 def test_review_absent_fail_closed(self):
  # No approved UI review record is shipped and no default bypass.
  with tempfile.TemporaryDirectory()as d:
   f=Path(d)/'unreviewed.json';f.write_text('{}')
   with self.assertRaises(ValueError):g.review(f,g.sha(f.read_bytes()))
 def test_future_metadata_binding_model(self):
  # Synthetic metadata only, no signed candidate/authentic approval.
  keys=('source_commit','source_tree','source_manifest_sha256','java_list_sha256','dex_sha256','dex_bytes','dex_classlist_sha256','native_closure_sha256','native_modes_sha256','native_exports_sha256')
  d={k:('a'*64 if k!='dex_bytes'else 1234)for k in keys}
  raw=b'illustrative binary manifest bytes';q=g.review_binding(d,'b'*64,raw,'c'*64)
  self.assertEqual(set(q),set(keys)|{'review_sha256','signer_public_key_sha256','next_manifest_axml_sha256'})
  self.assertEqual({k:q[k]for k in keys},d);self.assertEqual(q['review_sha256'],'b'*64)
  self.assertEqual(q['signer_public_key_sha256'],'c'*64);self.assertEqual(q['next_manifest_axml_sha256'],g.sha(raw))
 def test_ingress_unchanged(self):g.ingress()
def main():
 ap=argparse.ArgumentParser()
 for n in ('old-apk','old-core','old-manifest','tools','jar','javac','binder','native','native-stage'):ap.add_argument('--'+n,type=Path,required=True)
 a=ap.parse_args();old,oc,dex,oe=g.old_archive(a.old_apk,a.old_core,tools=a.tools)
 TestGate.old=old;TestGate.old_core=oc;TestGate.old_elf=oe;TestGate.native=a.native;TestGate.native_stage=a.native_stage.resolve();TestGate.old_manifest=g.pin(a.old_manifest,g.OLDMAN,16384);TestGate.old_dex=dex;TestGate.tools=a.tools;TestGate.jar=a.jar;TestGate.javac=a.javac;TestGate.binder=a.binder
 s=unittest.defaultTestLoader.loadTestsFromTestCase(TestGate);res=unittest.TextTestRunner(verbosity=2).run(s)
 print(json.dumps({'scope':'manifest_only_and_binder_D8_probe_not_installable_APK_no_sign','tests':res.testsRun,'passed':res.wasSuccessful(),'source_hostile':38,'typed_hostile':11,'binary_manifest_hostile':3,'native_closure_hostile':4,'explicit_build_refusal':1,'same_file_rebuild_refusal':1,'signer_model_hostile':8,'manifest_probe':getattr(TestGate,'binary_proof',None),'old_fallback_verified':True,'package':g.NEXT,'native_symbols_binder':26,'network':False,'signed':False,'physical_install':False},sort_keys=True))
 return 0 if res.wasSuccessful()else 1
if __name__=='__main__':raise SystemExit(main())
