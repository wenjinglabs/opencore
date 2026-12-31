#!/usr/bin/env python3
"""Actual prior/closed review source preflight + authored hostile metadata.
No actual new Core/APK packaging, signing, installs, or network.
"""
import argparse,copy,json,tempfile,types,unittest
from pathlib import Path
import assemble as c
import postpack
b=c.b;v=c.v

def fake_audit(r):
    # Author synthetic identity hash/offset solely for validator tests;
    # never pass to actual signed or Core build gate.
    return {'status':'ok','scope':'same_next_signed_update_not_original_024_upgrade_not_phone','package':v.PKG,'version':c.VERSION,'previous_version':'0.26.0','apk_sha256':'1'*64,'signer_sha256':v.PREV_CERT,'signer_public_key_sha256':v.PREV_KEY,'min_api':29,'target_api':35,'permissions':0,'activities':9,'exported_activities':1,'java_classes':756,'jni_exports':126,'native_sha256':v.NATIVE,'native_source_count':331,'all_native_source_modes_verified':True,'old_fallback_unchanged':True,'previous_next_unchanged':True,'same_next_signer':True,'previous_apk_sha256':v.PREV_APK,'previous_core_sha256':v.PREV_CORE,'data_migration':False,'network':False,'physical_install_tested':False,'source_remote_commit':c.REMOTE,'source_remote_tree':c.TREE,'native_data_offset':16384,**v.g.review_binding(r,c.REVIEW,b'',v.PREV_KEY),'next_manifest_axml_sha256':v.NEXT_AXML}
class Test(unittest.TestCase):
 def accepted(self):
    d=fake_audit(self.r);raw=b.canonical(d);return c.audit_shape(raw,self.r,d['apk_sha256'],b.sha(raw),c.REVIEW),b.sha(raw)
 def test_actual_closed_review_sources_prior_core(self):
    self.assertEqual(c.preflight_result(self.a),json.loads((c.H/'results/closed-preflight.json').read_text()));self.assertEqual(len(self.data),339);self.assertEqual(sum(n.startswith('source/')for n in self.data),331);self.assertEqual(sum(m==0o755 for _,m in self.data.values()),44)
 def test_exact_signed_audit_all_fields_and_missing(self):
    d,ah=self.accepted();self.assertEqual(set(d),c.AUDIT_KEYS)
    mutations={'status':'invalid','scope':'distinct_next_test_not_upgrade_not_phone','package':v.g.OLD,'version':'0.26.0','previous_version':'0.25.0','apk_sha256':v.PREV_APK,'signer_sha256':v.p.SIGNER,'signer_public_key_sha256':v.p.PUBKEY,'min_api':28,'target_api':36,'permissions':1,'activities':10,'exported_activities':2,'java_classes':749,'jni_exports':127,'native_sha256':'2'*64,'native_source_count':332,'all_native_source_modes_verified':False,'old_fallback_unchanged':False,'previous_next_unchanged':False,'same_next_signer':False,'previous_apk_sha256':v.u.PREV_APK,'previous_core_sha256':v.u.PREV_CORE,'data_migration':True,'network':True,'physical_install_tested':True,'native_data_offset':True,'review_sha256':'3'*64,'source_commit':v.PREV_LOCAL,'source_tree':v.PREV_TREE,'source_remote_commit':v.PREV_REMOTE,'source_remote_tree':v.PREV_TREE,'source_manifest_sha256':v.PREV_ORIGINAL,'java_list_sha256':v.PREV_JAVA,'dex_sha256':v.PREV_DEX,'dex_bytes':819488,'dex_classlist_sha256':v.PREV_CLASS,'native_closure_sha256':'6'*64,'native_modes_sha256':'7'*64,'native_exports_sha256':'8'*64,'next_manifest_axml_sha256':v.PREV_AXML}
    self.assertEqual(set(mutations),c.AUDIT_KEYS)
    for n,x in mutations.items():
        q=dict(d);q[n]=x;raw=b.canonical(q)
        with self.subTest(n=n),self.assertRaises(ValueError):c.audit_shape(raw,self.r,d['apk_sha256'],b.sha(raw),c.REVIEW)
    for n in d:
        q=dict(d);del q[n];raw=b.canonical(q)
        with self.subTest(missing=n),self.assertRaises(ValueError):c.audit_shape(raw,self.r,d['apk_sha256'],b.sha(raw),c.REVIEW)
    for q in (dict(d,foo=1),dict(d,permissions=False),dict(d,native_data_offset=16385),dict(d,native_data_offset=16*1024*1024),dict(d,signer_sha256='9'*64)):
        raw=b.canonical(q)
        with self.assertRaises(ValueError):c.audit_shape(raw,self.r,d['apk_sha256'],b.sha(raw),c.REVIEW)
    raw=b.canonical(d);dup=raw.replace(b'{\n',b'{\n  "status":"ok",\n',1)
    for x,h in [(raw,'f'*64),(dup,b.sha(dup))]:
        with self.assertRaises(ValueError):c.audit_shape(x,self.r,d['apk_sha256'],h,c.REVIEW)
 def test_exact_schema3_no_new_fields_or_migration_claim(self):
    d,ah=self.accepted();m=c.metadata(self.old,self.r,d,ah,12345,c.REVIEW)
    self.assertEqual(set(m),set(self.old));self.assertEqual(m['schema_version'],3);self.assertEqual(m['version'],'0.27.0');self.assertEqual(m['previous_version'],'0.26.0');self.assertEqual(m['previous_core_sha256'],v.PREV_CORE);self.assertEqual(m['previous_apk_sha256'],v.PREV_APK);self.assertEqual(m['source_remote_commit'],c.REMOTE);self.assertEqual(m['source_remote_tree'],c.TREE);self.assertEqual(m['review_sha256'],c.REVIEW);self.assertFalse(m['data_migration']);self.assertFalse(m['upgrade_0_24']);self.assertFalse(m['physical_install_tested']);self.assertEqual(m['signer_sha256'],v.PREV_CERT);self.assertEqual(m['signer_public_key_sha256'],v.PREV_KEY)
    self.assertEqual({k:z for k,z in self.old.items()if k.startswith(('native_','typed_','preview_'))},{k:z for k,z in m.items()if k.startswith(('native_','typed_','preview_'))})
    for old in (dict(self.old,upgrade_0_24=True),dict(self.old,data_migration=True),dict(self.old,signer_sha256=v.p.SIGNER),dict(self.old,previous_next_unchanged=False),dict(self.old,same_next_signer=False),dict(self.old,native_unchanged=False)):
        with self.assertRaises(ValueError):c.metadata(old,self.r,d,ah,12345,c.REVIEW)
    for r,size in [(dict(self.r,source_remote_tree=v.PREV_TREE),12345),(self.r,True),(self.r,0)]:
        with self.assertRaises(ValueError):c.metadata(self.old,r,d,ah,size,c.REVIEW)
 def test_no_pack_without_switch_and_review(self):
    with self.assertRaises(ValueError):c.build(types.SimpleNamespace(explicit_reviewed_next_update_assembly=False))
    with self.assertRaises(ValueError):postpack.verify_inputs(types.SimpleNamespace(explicit_postpack_rebuild=False))
    a=copy.copy(self.a);a.review_sha='0'*64
    with self.assertRaises(ValueError):c.exact_review(a)
    with tempfile.TemporaryDirectory()as t:
        a=copy.copy(self.a);a.review=Path(t)/'missing.json'
        with self.assertRaises(OSError):c.exact_review(a)
        for n in ('OpenCoreNativeCore-0.27.0-arm64.zip','OpenCoreNativeCoreNext-0.26.0-arm64.zip','WIP.zip'):
            with self.assertRaises(ValueError):c.artifact_path(Path(t)/n,self.a.repo)
 def test_canonical_tiny_synthetic_zip_not_real_core(self):
    data={'note.txt':(b'fixture only\n',0o644),'bin/script.sh':(b'#!/bin/sh\n',0o755),'manifest.json':(b'{"synthetic":true}',0o644)};raw=b.canonical_archive(data)
    with tempfile.TemporaryDirectory()as t:self.assertEqual(b.verify_data(raw,data,t),b.sha(raw))
    for bad in (raw+b'\0',raw[:-1],raw[:100]):
        with tempfile.TemporaryDirectory()as t:
            with self.assertRaises(ValueError):b.verify_data(bad,data,t)
def main():
    ap=argparse.ArgumentParser(description=__doc__);c.arguments(ap);a=ap.parse_args();r,old,data,count=c.preflight(a,True);Test.a=a;Test.r=r;Test.old=old;Test.data=data
    res=unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Test));print(json.dumps({'scope':'actual_prior_and_closed_review_source_preflight_synthetic_only_no_new_core_pack','tests':res.testsRun,'passed':res.wasSuccessful(),'signed_audit_field_mutations':len(c.AUDIT_KEYS),'signed_audit_missing_fields':len(c.AUDIT_KEYS),'signed_audit_other_refusals':7,'canonical_tiny_zip_only':True,'new_apk_verified':False,'new_core_built':False,'network':False},sort_keys=True));return 0 if res.wasSuccessful()else 1
if __name__=='__main__':raise SystemExit(main())
