#!/usr/bin/env python3
"""Exact reviewed .24 staged source and old signed native closure prep."""
import argparse,json,stat,zipfile,re,hashlib
from pathlib import Path
import gate
p=argparse.ArgumentParser()
for n in ('stage','repo','old-apk','old-core','out'):p.add_argument('--'+n,type=Path,required=True)
a=p.parse_args();req=gate.req;oldapk,oldcore,d,e=gate.previous(a.old_apk,a.old_core)
review=Path(__file__).resolve().parent.parent/'release-024-class-allowlist'
sourcedata=gate.p.read(review/'reviewed-sources.sha256',65536);req(gate.sha(sourcedata)==gate.APPROVED_SOURCE_SHA,'exact independent review list')
source={}
for l in sourcedata.decode('ascii').splitlines():
 m=re.fullmatch('([0-9a-f]{64})  (io/opencore/voxelpreview/[A-Za-z0-9]+\\.java)',l);req(m is not None and m[2]not in source,'source list');source[m[2]]=m[1]
req(len(source)==74,'reviewed exact74 sources');root=a.stage/gate.PREFIX
req(not root.is_symlink() and all(not f.is_symlink()for f in root.rglob('*')),'no staged Java symlink');files={f.relative_to(root).as_posix():f for f in root.rglob('*')if f.is_file()};req(set(files)==set(source),'staged source exact74 reviewed')
req(not a.out.exists(),'fresh source snapshot');a.out.mkdir(parents=True);total=0
for n,f in sorted(files.items()):
 req(f.is_file()and not f.is_symlink()and stat.S_ISREG(f.stat().st_mode),'exact regular staged Java');b=gate.p.read(f,1024*1024);req(gate.sha(b)==source[n],'exact reviewed source '+n);total+=len(b);(a.out/Path(n).name).write_bytes(b)
gate.old.binder_source((a.out/'EditableScene3DPreview.java').read_bytes());manifest=gate.p.read(a.stage/gate.MAN,65536);req(gate.sha(manifest)==gate.APPROVED_MANIFEST_SHA,'exact reviewed .24 manifest source');gate.source_manifest_pair(gate.p.git(a.repo,'show',gate.PREV_LOCAL+':'+gate.MAN),manifest);(a.out/'AndroidManifest.xml').write_bytes(manifest)
gate.ingress_unchanged(a.stage/'native-evaluation/native-preview-telemetry')
# Native source closure is byte/mode identical to already signed .23 Core;
# the stage may contain unrelated source experiments, but no new Core inputs.
paths={n for n in oldcore.namelist()if n.startswith('source/')};count=0
for n in sorted(paths):
 f=a.stage/n[7:];req(f.is_file()and not f.is_symlink() and f.stat().st_mode&0o777==(oldcore.getinfo(n).external_attr>>16)&0o777 and gate.p.read(f,1024*1024)==oldcore.read(n),'staged prior native source exact '+n);count+=1
req(count==272,'exact unchanged272 native source files');print(json.dumps({'status':'ok','scope':'exact_reviewed_024_candidate_source_snapshot_not_signed','java_files':74,'java_text_bytes':total,'reviewed_source_list_sha256':gate.APPROVED_SOURCE_SHA,'manifest_sha256':gate.APPROVED_MANIFEST_SHA,'native_source_unchanged_count':count,'native_sha256':gate.NATIVE_SHA,'worker_released_023_unchanged':True},indent=2,sort_keys=True))
