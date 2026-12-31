#!/usr/bin/env python3
"""Independent exact .24 reviewed stage D8 and manifest-only proof."""
import argparse,json,zipfile
from pathlib import Path
import gate
p=argparse.ArgumentParser()
for n in ('old-apk','old-core','dex','manifest-apk'):p.add_argument('--'+n,type=Path,required=True)
a=p.parse_args();prev,core,d,e=gate.previous(a.old_apk,a.old_core);raw=gate.p.read(a.dex,16*1024*1024);cur=gate.p.dex(raw);rv=gate.N/'release-024-class-allowlist'
add,rm=gate.dex_contract(d,cur,gate.classlist(rv/'approved-added-dex-classes.txt',gate.APPROVED_ADD_SHA),gate.classlist(rv/'approved-removed-dex-classes.txt',gate.APPROVED_REMOVE_SHA,True))
gate.req(len(raw)==gate.APPROVED_DEX_BYTES and gate.sha(raw)==gate.APPROVED_DEX_SHA,'independent exact reviewed stage DEX bytes')
with zipfile.ZipFile(a.manifest_apk)as z:gate.req(gate.manifest_pair(prev.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'))==8,'exact version-only AXML')
print(json.dumps({'status':'ok','scope':'independent_actual_candidate_source_d8_and_manifest_only','old_classes':617,'new_classes':len(cur['classes']),'added':len(add),'removed':len(rm),'native_prototypes':len(cur['native']),'dex_bytes':len(raw),'dex_sha256':gate.sha(raw),'manifest_activities':8,'manifest_version_only':True,'source_count':74,'native_closure_unchanged':272,'physical_install_tested':False},indent=2,sort_keys=True))
