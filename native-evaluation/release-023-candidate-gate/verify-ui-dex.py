#!/usr/bin/env python3
"""Verify expected class inventory compiled independently from approved source.
The inputs here are D8 output and manifest-only fixture, not a signed APK.
"""
import argparse,json,zipfile
from pathlib import Path
import gate
p=argparse.ArgumentParser()
for n in ('old-apk','dex','manifest-apk','out-list','source-proof'):p.add_argument('--'+n,type=Path,required=True)
a=p.parse_args();req=gate.req
_,base=gate.old.archive(a.old_apk,16*1024*1024,1466983,gate.old.APK_SHA);old=gate.p.dex(base.read('classes.dex'))
raw=gate.p.read(a.dex,16*1024*1024);new=gate.p.dex(raw);added=new['classes']-old['classes'];data=('\n'.join(sorted(added))+'\n').encode('ascii')
req(gate.sha(data)==gate.APPROVED_CLASSES_SHA,'independent source D8 class inventory must match both reviewed builds');req(not a.out_list.exists(),'fresh list only');a.out_list.write_bytes(data)
gate.dex_contract(old,new,gate.reviewed_classlist(a.out_list,gate.APPROVED_CLASSES_SHA))
with zipfile.ZipFile(a.manifest_apk)as z:req(gate.manifest_pair(base.read('AndroidManifest.xml'),z.read('AndroidManifest.xml'))==8,'manifest-only exact new typed Activity')
source=gate.p.loads(gate.p.read(a.source_proof,65536));req(source['status']=='ok' and source['source_count']==73 and source['prior_unchanged']==58 and source['added']==12 and source['changed']==3,'independent source snapshot proof')
print(json.dumps({'status':'ok','scope':'independent_reviewed_ui_source_d8_and_manifest_only_not_signed_apk','source_count':73,'old_classes_retained':len(old['classes']),'new_classes':len(new['classes']),'added_classes':len(added),'added_classlist_sha256':gate.APPROVED_CLASSES_SHA,'exact_native_prototypes':len(new['native']),'manifest_activities':8,'manifest_new_config_changes':1184,'version_code':23,'manifest_only':True,'independent_dex_bytes':len(raw),'independent_dex_sha256':gate.sha(raw),'physical_install_tested':False},indent=2,sort_keys=True))
