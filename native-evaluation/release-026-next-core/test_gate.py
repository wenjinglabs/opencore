#!/usr/bin/env python3
"""Actual exact prior/Core/source review preflight; synthetic metadata gates only.
No new APK/Core packaging, signing, installation or remote access.
"""
import argparse,copy,json,stat,tempfile,types,unittest,zipfile
from pathlib import Path
import assemble as c
import postpack
b=c.b;u=c.u

def authored_audit(r):
    # Pure shape fixture. Deliberately invented candidate artifact hash and
    # offset; never passed to actual signed verifier or used as a release.
    h='1'*64;d={'status':'ok','scope':c.SCOPE,'package':u.PKG,'version':c.VERSION,'previous_version':'0.25.0','apk_sha256':h,'signer_sha256':u.PREV_CERT,'signer_public_key_sha256':u.PREV_PUBLIC_KEY,
    'min_api':29,'target_api':35,'permissions':0,'activities':9,'exported_activities':1,'java_classes':749,'jni_exports':126,'native_sha256':u.NATIVE,'native_source_count':331,'all_native_source_modes_verified':True,'old_fallback_unchanged':True,'previous_next_unchanged':True,'same_next_signer':True,'previous_apk_sha256':u.PREV_APK,'previous_core_sha256':u.PREV_CORE,'data_migration':False,'network':False,'physical_install_tested':False,
    'native_data_offset':16384,**u.g.review_binding(r,c.REVIEW,b'',u.PREV_PUBLIC_KEY)}
    d['next_manifest_axml_sha256']=u.NEXT_AXML;return d
class Test(unittest.TestCase):
 def accepted_model(self):
    d=authored_audit(self.r);raw=b.canonical(d);return c.audit_shape(raw,self.r,d['apk_sha256'],b.sha(raw)),b.sha(raw)
 def test_actual_closed_source_preflight(self):
    self.assertEqual(c.preflight_result(self.a),json.loads((c.H/'results/preflight.json').read_text()))
    self.assertEqual(len(self.data),339);self.assertEqual(sum(n.startswith('source/')for n in self.data),331);self.assertEqual(sum(m==0o755 for _,m in self.data.values()),44)
 def test_signed_audit_shape_hostile(self):
    d,ah=self.accepted_model();self.assertEqual(set(d),c.AUDIT_KEYS)
    changes={'status':'invalid','scope':'distinct_next_test_not_upgrade_not_phone','package':u.g.OLD,'version':'0.25.0','previous_version':'0.24.0','apk_sha256':u.PREV_APK,'signer_sha256':u.p.SIGNER,'signer_public_key_sha256':u.p.PUBKEY,'min_api':28,'target_api':36,'permissions':1,'activities':10,'exported_activities':2,'java_classes':724,'jni_exports':127,'native_sha256':'2'*64,'native_source_count':332,'all_native_source_modes_verified':False,'old_fallback_unchanged':False,'previous_next_unchanged':False,'same_next_signer':False,'previous_apk_sha256':u.g.OLDAPK,'previous_core_sha256':u.g.OLDCORE,'data_migration':True,'network':True,'physical_install_tested':True,'native_data_offset':True,'review_sha256':'3'*64,'source_commit':'4'*40,'source_tree':'5'*40,'source_manifest_sha256':u.PREV_ORIGINAL_MANIFEST,'java_list_sha256':u.PREV_JAVA,'dex_sha256':u.PREV_DEX,'dex_bytes':798804,'dex_classlist_sha256':u.PREV_DCLASS,'native_closure_sha256':'6'*64,'native_modes_sha256':'7'*64,'native_exports_sha256':'8'*64,'next_manifest_axml_sha256':u.PREV_AXML}
    self.assertEqual(set(changes),c.AUDIT_KEYS)
    for n,v in changes.items():
        q=dict(d);q[n]=v;r=b.canonical(q)
        with self.subTest(n=n),self.assertRaises(ValueError):c.audit_shape(r,self.r,d['apk_sha256'],b.sha(r))
    # Exact missing/extra fields, types, wrong input hash and duplicate JSON.
    for n in d:
        q=dict(d);del q[n];r=b.canonical(q)
        with self.subTest(missing=n),self.assertRaises(ValueError):c.audit_shape(r,self.r,d['apk_sha256'],b.sha(r))
    for bad in (dict(d,foo=1),dict(d,permissions=False),dict(d,native_data_offset=16385),dict(d,native_data_offset=16*1024*1024),dict(d,signer_sha256='9'*64)):
        r=b.canonical(bad)
        with self.assertRaises(ValueError):c.audit_shape(r,self.r,d['apk_sha256'],b.sha(r))
    r=b.canonical(d);dup=r.replace(b'{\n',b'{\n  "status":"ok",\n',1)
    for raw,h in [(r,'f'*64),(dup,b.sha(dup))]:
        with self.assertRaises(ValueError):c.audit_shape(raw,self.r,d['apk_sha256'],h)
 def test_unsigned_metadata_no_mixed_review_or_compatibility_claim(self):
    d,ah=self.accepted_model();m=c.metadata(self.old,self.r,self.remote,d,ah,123456)
    self.assertEqual(m['version'],'0.26.0');self.assertEqual(m['previous_version'],'0.25.0');self.assertEqual(m['previous_core_sha256'],u.PREV_CORE);self.assertEqual(m['previous_apk_sha256'],u.PREV_APK)
    self.assertEqual(m['signer_sha256'],u.PREV_CERT);self.assertEqual(m['signer_public_key_sha256'],u.PREV_PUBLIC_KEY);self.assertTrue(m['same_next_signer']);self.assertFalse(m['upgrade_0_24']);self.assertFalse(m['data_migration']);self.assertFalse(m['physical_install_tested'])
    self.assertEqual(set(m)-set(self.old),c.ADDITIONAL_META)
    self.assertEqual({k:v for k,v in self.old.items()if k.startswith(('native_','typed_','preview_'))},{k:v for k,v in m.items()if k in self.old and k.startswith(('native_','typed_','preview_'))})
    self.assertEqual(m['apk_resources_sha256'],u.RESOURCES);self.assertEqual(m['source_remote_commit'],c.REMOTE);self.assertEqual(m['source_remote_tree'],c.TREE)
    for remote,size in [({'source_remote_commit':'f'*40,'source_remote_tree':c.TREE},1234),(dict(self.remote),True),(dict(self.remote),0)]:
        with self.assertRaises(ValueError):c.metadata(self.old,self.r,remote,d,ah,size)
    for old in [dict(self.old,previous_version='0.22.0'),dict(self.old,upgrade_0_24=True),dict(self.old,data_migration=True),dict(self.old,signer_sha256=u.p.SIGNER)]:
        with self.assertRaises(ValueError):c.metadata(old,self.r,self.remote,d,ah,1234)
 def test_exact_review_refusal_and_no_build_switch(self):
    with self.assertRaises(ValueError):c.build(types.SimpleNamespace(explicit_reviewed_next_update_assembly=False))
    with self.assertRaises(ValueError):postpack.verify_inputs(types.SimpleNamespace(explicit_postpack_rebuild=False))
    a=copy.copy(self.a);a.review_sha='0'*64
    with self.assertRaises(ValueError):c.exact_review(a)
    with tempfile.TemporaryDirectory()as t:
        p=Path(t)/'missing.json';a=copy.copy(self.a);a.review=p
        with self.assertRaises(OSError):c.exact_review(a)
        a.remote_repo=a.repo
        with self.assertRaises(ValueError):c.remote_proof(a,self.r,{},b'')
        for n in ('OpenCoreNativeCore-0.26.0-arm64.zip','OpenCoreNativeCoreNext-0.25.0-arm64.zip','WIP.zip'):
            with self.assertRaises(ValueError):c.artifact_path(Path(t)/n,self.a.repo)
 def test_canonical_small_synthetic_zip_only(self):
    # Exercise the frozen canonical serializer/re-extract on two authored
    # tiny test leaves; no actual Core archive (no binary/source payloads).
    data={'note.txt':(b'fixture only\n',0o644),'bin/script.sh':(b'#!/bin/sh\n',0o755),'manifest.json':(b'{"synthetic":true}',0o644)}
    raw=b.canonical_archive(data)
    with tempfile.TemporaryDirectory()as t:
        self.assertEqual(b.verify_data(raw,data,t),b.sha(raw))
    for malformed in (raw+b'\0',raw[:-1],raw[:100]):
        with tempfile.TemporaryDirectory()as t:
            with self.assertRaises(ValueError):b.verify_data(malformed,data,t)

def main():
 ap=argparse.ArgumentParser(description=__doc__);c.arguments(ap);a=ap.parse_args();r,remote,old,data=c.preflight(a);Test.a=a;Test.r=r;Test.remote=remote;Test.old=old;Test.data=data
 res=unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Test));print(json.dumps({'scope':'actual_previous_artifacts_and_closed_source_review_preflight_plus_synthetic_metadata_no_candidate_pack','tests':res.testsRun,'passed':res.wasSuccessful(),'signed_audit_field_mutations':len(c.AUDIT_KEYS),'signed_audit_missing_fields':len(c.AUDIT_KEYS),'signed_audit_other_refusals':7,'canonical_tiny_zip_only':True,'new_apk_verified':False,'new_core_built':False,'network':False},sort_keys=True));return 0 if res.wasSuccessful()else 1
if __name__=='__main__':raise SystemExit(main())
