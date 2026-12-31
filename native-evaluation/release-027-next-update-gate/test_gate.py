#!/usr/bin/env python3
"""Source-only prior artifact and manifest-only probes; no .27 APK/keys."""
import argparse,copy,json,tempfile,types,unittest,zipfile
from pathlib import Path
import gate as v
u=v.u;g=v.g;p=v.p;X=v.X;A=v.A

def app(r):return r.find('application')
def xml(r):g.ET.register_namespace('android',A);return g.ET.tostring(r,encoding='utf-8',xml_declaration=True)
def signer(cert=v.PREV_CERT,key=v.PREV_KEY):return 'Verified using v3 scheme (APK Signature Scheme v3): true\nNumber of signers: 1\nSigner #1 certificate SHA-256 digest: '+cert+'\nSigner #1 public key SHA-256 digest: '+key+'\n'
def fake_review():
    # Authored shape ONLY, never used with real source or APK.
    return {'schema_version':1,'package':v.PKG,'version':v.VERSION,'mode':'next_same_signer_update','source_manifest_sha256':v.ORIGINAL,'java_list_sha256':'1'*64,'dex_sha256':'2'*64,'dex_bytes':819488,'dex_classlist_sha256':'3'*64,'dex_class_count':750,'native_sha256':v.NATIVE,'native_closure_sha256':v.CLOSURE,'native_modes_sha256':v.MODES,'native_exports_sha256':v.EXPORTS,'source_commit':'4'*40,'source_tree':'5'*40,'source_remote_commit':'6'*40,'source_remote_tree':'5'*40,'previous_apk_sha256':v.PREV_APK,'previous_core_sha256':v.PREV_CORE,'signer_sha256':v.PREV_CERT,'signer_public_key_sha256':v.PREV_KEY}
class Test(unittest.TestCase):
 def setUp(self):
    self.before=(v.H/'previous-026-original-manifest.xml').read_bytes();self.candidate=u.version_bytes(self.before,('26','0.26.0'),('27',v.VERSION));self.next=v.next_manifest(self.before,self.candidate)
 def test_exact_preflight(self):
    self.assertEqual(v.preflight(self.args),json.loads((v.H/'results/preflight.json').read_text()));self.assertEqual(self.next,(v.H/'next-manifest.provisional.xml').read_bytes());r=g.xml(self.next)
    self.assertEqual(r.get('package'),v.PKG);self.assertEqual(r.get(X+'versionCode'),'27');self.assertEqual(r.get(X+'versionName'),v.VERSION);self.assertEqual(app(r).get(X+'label'),v.LABEL);self.assertEqual(app(r).get(X+'name'),g.OLD+'.VoxelApplication');self.assertEqual(len(app(r)),9);self.assertEqual([x.get(X+'name')for x in app(r)if x.get(X+'exported')=='true'],[g.OLD+'.LauncherActivity']);self.assertTrue(all(x.get(X+'name').startswith(g.OLD+'.')for x in app(r)))
 def test_source_mutations(self):
    cases=[lambda r:r.set('package',v.PKG),lambda r:r.set('package',g.OLD+'.bad'),lambda r:r.set(X+'versionCode','26'),lambda r:r.set(X+'versionCode','28'),lambda r:r.set(X+'versionName','0.26.0'),lambda r:r.set(X+'sharedUserId',g.OLD),lambda r:g.ET.SubElement(r,'uses-permission',{X+'name':'android.permission.INTERNET'}),lambda r:g.ET.SubElement(r,'uses-permission',{X+'name':'android.permission.REQUEST_INSTALL_PACKAGES'}),lambda r:g.ET.SubElement(r,'queries'),lambda r:app(r).set(X+'allowBackup','true'),lambda r:app(r).set(X+'debuggable','true'),lambda r:app(r).set(X+'testOnly','true'),lambda r:app(r).set(X+'usesCleartextTraffic','true'),lambda r:app(r).set(X+'name',v.PKG+'.VoxelApplication'),lambda r:app(r).set(X+'label','other'),lambda r:app(r)[-1].set(X+'exported','true'),lambda r:app(r)[-1].set(X+'name','.NewActivity'),lambda r:app(r)[-1].set(X+'launchMode','singleTask'),lambda r:g.ET.SubElement(app(r),'provider',{X+'name':'.Migration',X+'authorities':g.OLD}),lambda r:g.ET.SubElement(app(r),'service',{X+'name':'.Sync'}),lambda r:g.ET.SubElement(app(r),'receiver',{X+'name':'.Updater'}),lambda r:app(r).remove(app(r)[-1])]
    for i,fn in enumerate(cases):
        r=g.xml(self.candidate);fn(r)
        with self.subTest(i=i),self.assertRaises(ValueError):v.next_manifest(self.before,xml(r))
    for b in (self.candidate+b'\n',self.candidate+b'<bad/>',b'\0',self.before):
        with self.assertRaises(ValueError):v.next_manifest(self.before,b)
 def probe(self,raw):
    with tempfile.TemporaryDirectory()as d:
        t=Path(d);m=t/'AndroidManifest.xml';m.write_bytes(raw);a=t/'manifest-only-probe.zip';p.cmd(self.args.tools/'aapt2','link','-I',self.args.jar,'--manifest',m,'-o',a)
        with zipfile.ZipFile(a)as z:self.assertEqual(set(z.namelist()),{'AndroidManifest.xml','resources.arsc'});b=z.read('AndroidManifest.xml');res=z.read('resources.arsc')
        return b,res,p.cmd(self.args.tools/'aapt2','dump','permissions',a).decode().strip(),p.cmd(self.args.tools/'aapt2','dump','badging',a).decode()
 def test_actual_manifest_only_binary(self):
    b,res,perm,badge=self.probe(self.next);self.assertEqual(v.binary_manifest(self.axml,b),9);self.assertEqual(res,self.resources);self.assertEqual(v.sha(res),v.RESOURCES);self.assertEqual(perm,'package: '+v.PKG);self.assertIn("package: name='"+v.PKG+"' versionCode='27' versionName='0.27.0'",badge);self.assertIn("application: label='"+v.LABEL+"'",badge);self.assertIn("launchable-activity: name='"+g.OLD+".LauncherActivity'",badge)
    type(self).proof={'manifest_axml_bytes':len(b),'manifest_axml_sha256':v.sha(b),'manifest_source_sha256':v.sha(self.next),'resources_bytes':len(res),'resources_sha256':v.sha(res),'permissions':0,'activities':9}
 def test_binary_wrong_identity_versions_permissions(self):
    cases=[lambda r:r.set('package',g.OLD),lambda r:r.set('package',v.PKG+'.bad'),lambda r:r.set(X+'versionCode','26'),lambda r:r.set(X+'versionCode','28'),lambda r:r.set(X+'versionName','0.26.0'),lambda r:g.ET.SubElement(r,'uses-permission',{X+'name':'android.permission.INTERNET'}),lambda r:app(r).set(X+'name',v.PKG+'.VoxelApplication'),lambda r:app(r).set(X+'allowBackup','true'),lambda r:app(r)[-1].set(X+'exported','true')]
    for i,fn in enumerate(cases):
        r=g.xml(self.next);fn(r);b,_,_,_=self.probe(xml(r))
        with self.subTest(i=i),self.assertRaises(ValueError):v.binary_manifest(self.axml,b)
    with self.assertRaises(ValueError):v.binary_manifest(self.axml,self.axml)
 def test_exact_same_certificate_and_key(self):
    u.exact_next_signer(signer())
    cases=[signer(p.SIGNER,p.PUBKEY),signer('1'*64,'2'*64),signer(v.PREV_CERT,'2'*64),signer('1'*64,v.PREV_KEY),signer().replace('true','false'),signer().replace('signers: 1','signers: 2'),signer()+signer(),signer().replace('Signer #1 public key SHA-256 digest: ',''),signer()+'Number of signers: 2\n',signer()+'Verified using v3 scheme (APK Signature Scheme v3): false\n']
    for x in cases:
        with self.assertRaises(ValueError):u.exact_next_signer(x)
 def test_source_scope_and_future_class_scope(self):
    old=self.old_classes;q='Lio/opencore/voxelpreview/';new=old|{q+v.NEW_ROOT+';',q+v.NEW_ROOT+'$Report;',q+'FiniteScene3DInteractiveTicker$Extra;'};v.class_scope(old,new)
    bad=[old,new-{next(iter(old))},new|{q+'HostTest;'},new|{q+'PhoneProcessBoundary;'},new|{'Lio/opencore/voxelpreview/next/Other;'},new|{q+'Other;'},new|{q+'ManualFeedback$Unapproved;'},new|{q+'FiniteScene3DPreview$Test;'},new|{q+'FiniteContinuousMetrics$HostTest;'}]
    for x in bad:
        with self.assertRaises(ValueError):v.class_scope(old,x)
 def test_future_review_prior_and_remote_binding_refusals(self):
    d=fake_review();self.assertEqual(set(d),v.REVIEW_KEYS)
    with tempfile.TemporaryDirectory()as t:
        f=Path(t)/'fake-synthetic.json'
        with self.assertRaises(OSError):v.review(f,'0'*64)
        mutations={'schema_version':True,'package':g.OLD,'version':'0.26.0','mode':'separate_next_test','source_manifest_sha256':v.PREV_ORIGINAL,'java_list_sha256':False,'dex_sha256':'x','dex_bytes':True,'dex_classlist_sha256':None,'dex_class_count':749,'native_sha256':'0'*64,'native_closure_sha256':'0'*64,'native_modes_sha256':'0'*64,'native_exports_sha256':'0'*64,'source_commit':v.PREV_LOCAL,'source_tree':v.PREV_TREE,'source_remote_commit':v.PREV_REMOTE,'source_remote_tree':'7'*40,'previous_apk_sha256':u.PREV_APK,'previous_core_sha256':u.PREV_CORE,'signer_sha256':p.SIGNER,'signer_public_key_sha256':p.PUBKEY}
        self.assertEqual(set(mutations),v.REVIEW_KEYS)
        for n,b in mutations.items():
            x=dict(d);x[n]=b;f.write_text(json.dumps(x))
            with self.subTest(n=n),self.assertRaises(ValueError):v.review(f,v.sha(f.read_bytes()))
        for n in d:
            x=dict(d);del x[n];f.write_text(json.dumps(x))
            with self.subTest(missing=n),self.assertRaises(ValueError):v.review(f,v.sha(f.read_bytes()))
        # Shape acceptance only for local authored metadata; not a source
        # review, signed APK, or approval and does not enter signed().
        f.write_text(json.dumps(d));self.assertEqual(v.review(f,v.sha(f.read_bytes())),d)
        with self.assertRaises(ValueError):v.review(f,'a'*64)
 def test_unsigned_explicit_authorization_and_review_path_required(self):
    with self.assertRaises(ValueError):v.assemble_unsigned(types.SimpleNamespace(authorize_unsigned_build=False))
    with tempfile.TemporaryDirectory()as d:
        # Even the explicit switch cannot pass without the actual review.
        with self.assertRaises(OSError):v.assemble_unsigned(types.SimpleNamespace(authorize_unsigned_build=True,review=Path(d)/'missing.json',review_sha='0'*64))
        self.assertEqual(list(Path(d).iterdir()),[])
 def test_ingress_unchanged_and_native_rebuild_alias_refusal(self):
    g.ingress()
    with self.assertRaises(ValueError):g.dual_rebuild(self.args.native,self.args.native)
def main():
    ap=argparse.ArgumentParser(description=__doc__);v.arguments(ap);ap.add_argument('--jar',required=True,type=Path);a=ap.parse_args();z,cz,d,lib=v.previous(a);Test.args=a;Test.axml=z.read('AndroidManifest.xml');Test.resources=z.read('resources.arsc');Test.old_classes=d['classes'];res=unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Test));print(json.dumps({'scope':'actual_prior_026_and_manifest_only_027_probe_synthetic_hostiles_no_apk_build_or_sign','tests':res.testsRun,'passed':res.wasSuccessful(),'source_manifest_hostile':26,'actual_binary_hostile':10,'signer_hostile':10,'class_scope_hostile':9,'fake_review_field_mutations':len(v.REVIEW_KEYS),'fake_review_missing_fields':len(v.REVIEW_KEYS),'manifest_probe':getattr(Test,'proof',None),'network':False,'physical_install_tested':False,'explicit_unsigned_and_missing_review_refusals':2,'signed':False},sort_keys=True));return 0 if res.wasSuccessful()else 1
if __name__=='__main__':raise SystemExit(main())
