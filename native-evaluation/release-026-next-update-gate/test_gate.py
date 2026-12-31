#!/usr/bin/env python3
"""Prior actual artifacts + manifest-only AAPT2 and authored hostile tests.
No new application build, signing, install, endpoint, or final review record.
"""
import argparse,copy,json,tempfile,types,unittest,zipfile
from pathlib import Path
import gate as u
g=u.g;p=u.p;A=u.A;X=u.X

def app(r):return r.find('application')
def xml(r):
 g.ET.register_namespace('android',A)
 return g.ET.tostring(r,encoding='utf-8',xml_declaration=True)
def signer(c=u.PREV_CERT,k=u.PREV_PUBLIC_KEY):return 'Verified using v3 scheme (APK Signature Scheme v3): true\nNumber of signers: 1\nSigner #1 certificate SHA-256 digest: '+c+'\nSigner #1 public key SHA-256 digest: '+k+'\n'
class Test(unittest.TestCase):
 def setUp(self):
  self.prior=(u.HERE/'previous-025-original-manifest.xml').read_bytes();self.candidate=u.version_bytes(self.prior,('25','0.25.0'),('26','0.26.0'));self.next=u.next_manifest(self.prior,self.candidate)
 def test_exact_preflight(self):
  out=u.preflight(self.args);self.assertEqual(out,json.loads((u.HERE/'results/preflight.json').read_text()));self.assertEqual(len(u.source_shape(self.args.android/'src')),88)
  self.assertEqual(self.next,(u.HERE/'next-manifest.provisional.xml').read_bytes())
  r=g.xml(self.next);self.assertEqual(r.get('package'),u.PKG);self.assertEqual(r.get(X+'versionCode'),'26');self.assertEqual(r.get(X+'versionName'),'0.26.0');self.assertEqual(app(r).get(X+'label'),u.LABEL);self.assertEqual(app(r).get(X+'name'),g.OLD+'.VoxelApplication');self.assertEqual(len(app(r)),9)
  self.assertEqual([x.get(X+'name') for x in app(r) if x.get(X+'exported')=='true'],[g.OLD+'.LauncherActivity']);self.assertTrue(all(x.get(X+'name').startswith(g.OLD+'.') for x in app(r)))
 def test_source_manifest_hostiles(self):
  mutations=[lambda r:r.set('package',g.OLD+'.next'),lambda r:r.set('package',g.OLD+'.other'),lambda r:r.set(X+'versionCode','25'),lambda r:r.set(X+'versionCode','27'),lambda r:r.set(X+'versionName','0.25.0'),lambda r:r.set(X+'sharedUserId',g.OLD),lambda r:g.ET.SubElement(r,'uses-permission',{X+'name':'android.permission.INTERNET'}),lambda r:g.ET.SubElement(r,'uses-permission',{X+'name':'android.permission.REQUEST_INSTALL_PACKAGES'}),lambda r:g.ET.SubElement(r,'queries'),lambda r:app(r).set(X+'allowBackup','true'),lambda r:app(r).set(X+'testOnly','true'),lambda r:app(r).set(X+'debuggable','true'),lambda r:app(r).set(X+'usesCleartextTraffic','true'),lambda r:app(r).set(X+'name',u.PKG+'.VoxelApplication'),lambda r:app(r).set(X+'label','bad'),lambda r:app(r)[-1].set(X+'exported','true'),lambda r:app(r)[-1].set(X+'name','.OtherActivity'),lambda r:app(r)[-1].set(X+'launchMode','singleTask'),lambda r:g.ET.SubElement(app(r),'provider',{X+'name':'.Migration',X+'authorities':g.OLD}),lambda r:g.ET.SubElement(app(r),'service',{X+'name':'.Sync'}),lambda r:g.ET.SubElement(app(r),'receiver',{X+'name':'.Update'}),lambda r:app(r).remove(app(r)[-1])]
  for n,fn in enumerate(mutations):
   r=g.xml(self.candidate);fn(r)
   with self.subTest(n=n),self.assertRaises(ValueError):u.next_manifest(self.prior,xml(r))
  for b in (self.candidate+b'\n',self.candidate+b'<bad/>',b'\x00',self.prior):
   with self.assertRaises(ValueError):u.next_manifest(self.prior,b)
  self.assertEqual(len(mutations),22)
 def manifest_probe(self,raw):
  with tempfile.TemporaryDirectory()as d:
   t=Path(d);m=t/'AndroidManifest.xml';m.write_bytes(raw);a=t/'manifest-only.zip';p.cmd(self.args.tools/'aapt2','link','-I',self.args.jar,'--manifest',m,'-o',a)
   with zipfile.ZipFile(a)as z:
    self.assertEqual(set(z.namelist()),{'AndroidManifest.xml','resources.arsc'});b=z.read('AndroidManifest.xml');resources=z.read('resources.arsc')
   return b,p.cmd(self.args.tools/'aapt2','dump','permissions',a).decode().strip(),p.cmd(self.args.tools/'aapt2','dump','badging',a).decode(),resources
 def test_actual_binary_version_only(self):
  b,perm,badge,resources=self.manifest_probe(self.next);self.assertEqual(u.binary_manifest(self.axml,b),9);self.assertEqual(perm,'package: '+u.PKG);self.assertIn("package: name='"+u.PKG+"' versionCode='26' versionName='0.26.0'",badge);self.assertIn("application: label='"+u.LABEL+"'",badge);self.assertIn("launchable-activity: name='"+g.OLD+".LauncherActivity'",badge)
  self.assertEqual(resources,self.prior_resources);self.assertEqual(u.sha(resources),u.RESOURCES)
  type(self).proof={'resources_bytes':len(resources),'resources_sha256':u.sha(resources),'manifest_axml_bytes':len(b),'manifest_axml_sha256':u.sha(b),'manifest_source_sha256':u.sha(self.next),'permissions':0,'activities':9,'package':u.PKG}
 def test_actual_binary_reject_prior_original_wrong_version_and_permission(self):
  mutations=[lambda r:r.set('package',g.OLD),lambda r:r.set('package',u.PKG+'.wrong'),lambda r:r.set(X+'versionCode','25'),lambda r:r.set(X+'versionCode','27'),lambda r:r.set(X+'versionName','0.25.0'),lambda r:g.ET.SubElement(r,'uses-permission',{X+'name':'android.permission.INTERNET'}),lambda r:app(r).set(X+'name',u.PKG+'.VoxelApplication'),lambda r:app(r).set(X+'allowBackup','true'),lambda r:app(r)[-1].set(X+'exported','true')]
  for n,fn in enumerate(mutations):
   r=g.xml(self.next);fn(r);b,_,_,_=self.manifest_probe(xml(r))
   with self.subTest(n=n),self.assertRaises(ValueError):u.binary_manifest(self.axml,b)
  with self.assertRaises(ValueError):u.binary_manifest(self.axml,self.axml)
 def test_same_signer_policy(self):
  u.exact_next_signer(signer())
  cases=[signer(p.SIGNER,p.PUBKEY),signer('1'*64,'2'*64),signer(u.PREV_CERT,'2'*64),signer('1'*64,u.PREV_PUBLIC_KEY),signer().replace('true','false'),signer().replace('signers: 1','signers: 2'),signer()+signer(),signer().replace('Signer #1 public key SHA-256 digest: ',''),signer()+'Number of signers: 2\n',signer()+'Verified using v3 scheme (APK Signature Scheme v3): false\n']
  for n,s in enumerate(cases):
   with self.subTest(n=n),self.assertRaises(ValueError):u.exact_next_signer(s)
 def test_old_classes_and_new_ticker_scope(self):
  q='Lio/opencore/voxelpreview/';old=self.old_classes;new=old|{q+u.NEW_ROOT+';',q+u.NEW_ROOT+'$Run;',q+'FiniteScene3DManualActivity$Extra;'};u.class_scope(old,new)
  for bad in [old,new-{next(iter(old))},new|{q+'HostTest;'},new|{q+'PhoneProcessBoundary;'},new|{'Lio/opencore/voxelpreview/next/Other;'},new|{q+'Other;'},new|{q+'ManualFeedback$Unapproved;'},new|{q+'FiniteScene3DPreview$Test;'}]:
   with self.assertRaises(ValueError):u.class_scope(old,bad)
 def test_review_closed_missing(self):
  with tempfile.TemporaryDirectory()as d:
   t=Path(d)/'absent.json'
   with self.assertRaises(OSError):u.review(t,'0'*64)
   t.write_text('{}')
   with self.assertRaises(ValueError):u.review(t,u.sha(t.read_bytes()))
   # Prior .25 actual review cannot authorize a .26 update.
   r=u.N/'release-025-class-allowlist/approved-review.json'
   if r.is_file():
    with self.assertRaises(ValueError):u.review(r,u.sha(r.read_bytes()))
   # Authored fake shape for strict identity-field gate, never used for staging.
   base=dict(schema_version=1,package=u.PKG,version='0.26.0',mode='next_same_signer_update',source_manifest_sha256=u.CANDIDATE_MANIFEST,java_list_sha256='1'*64,dex_sha256='2'*64,dex_bytes=819488,dex_classlist_sha256='3'*64,dex_class_count=725,native_sha256=u.NATIVE,native_closure_sha256=u.CLOSURE,native_modes_sha256=u.MODES,native_exports_sha256=u.EXPORTS,source_commit='4'*40,source_tree='5'*40,previous_apk_sha256=u.PREV_APK,previous_core_sha256=u.PREV_CORE,signer_sha256=u.PREV_CERT,signer_public_key_sha256=u.PREV_PUBLIC_KEY)
   for k,v in [('package',g.OLD),('version','0.25.0'),('mode','distinct_test'),('signer_sha256',p.SIGNER),('signer_public_key_sha256',p.PUBKEY),('previous_apk_sha256','0'*64),('previous_core_sha256','0'*64),('native_sha256','0'*64),('schema_version',True),('dex_class_count',724),('dex_bytes',True)]:
    d=dict(base);d[k]=v;t.write_text(json.dumps(d))
    with self.subTest(k=k),self.assertRaises(ValueError):u.review(t,u.sha(t.read_bytes()))
 def test_unsigned_not_authorized(self):
  with self.assertRaises(ValueError):u.assemble_unsigned(types.SimpleNamespace(authorize_unsigned_build=False))
 def test_rebuild_same_file_refusal(self):
  with self.assertRaises(ValueError):g.dual_rebuild(self.args.native,self.args.native)
 def test_ingress_unchanged(self):g.ingress()
def main():
 ap=argparse.ArgumentParser(description=__doc__)
 for n in ('old24-apk','old24-core','prev-apk','prev-core','tools','native','native-rebuild-b','native-stage','android','jar'):ap.add_argument('--'+n,type=Path,required=True)
 args=ap.parse_args();z,_,d,_,_=u.previous(args);Test.args=args;Test.axml=z.read('AndroidManifest.xml');Test.prior_resources=z.read('resources.arsc');Test.old_classes=d['classes']
 res=unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Test))
 print(json.dumps({'scope':'actual_prior_artifacts_and_manifest_only_probes_no_026_apk_no_sign','tests':res.testsRun,'passed':res.wasSuccessful(),'source_manifest_hostile':26,'binary_hostile':10,'signer_hostile':10,'explicit_unsigned_refusal':1,'class_scope_hostile':8,'fake_review_identity_hostile':11,'manifest_probe':getattr(Test,'proof',None),'network':False,'signed':False,'physical_install_tested':False},sort_keys=True))
 return 0 if res.wasSuccessful()else 1
if __name__=='__main__':raise SystemExit(main())
