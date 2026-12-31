#!/usr/bin/env python3
"""Exact reviewed 0.22-derived UI source-class proof before version-only bump.
Build script independently compiles all these source files, never final APK.
"""
import argparse,hashlib,json,os,stat,zipfile
from pathlib import Path
import gate
OLD=gate.old.LOCAL
SRC='native-evaluation/voxel-opt/android/src/io/opencore/voxelpreview/'
MAN='native-evaluation/voxel-opt/android/AndroidManifest.xml'
ROOT=Path(__file__).resolve().parent
NEW={x+'.java'for x in gate.NEW_ROOTS};CHANGED={x+'.java'for x in gate.CHANGED_PRIOR_ROOTS}
# Exact reviewed integration report SHA, derived stage not an APK binary.
PROVISIONAL_REPORT_SHA='9174d12a0d976c4b473e51433cbffcfd78db0e6c3edbf56a94ebf243d2022e8f'
def main():
 p=argparse.ArgumentParser();p.add_argument('--repo',type=Path,required=True);p.add_argument('--android',type=Path,required=True);p.add_argument('--integration',type=Path,required=True);p.add_argument('--snapshot',type=Path,required=True)
 a=p.parse_args();req=gate.req;old=gate.p.git(a.repo,'ls-tree','-r','-z',OLD,'--',SRC).split(b'\0');prior={}
 for row in old:
  if not row:continue
  meta,path=row.split(b'\t',1);m,k,oid=meta.split();path=path.decode();rel=path[len(SRC):]
  req(m==b'100644'and k==b'blob'and '/'not in rel and rel.endswith('.java'),'old flat bounded Java source');prior[rel]=oid.decode()
 path=a.android/'src/io/opencore/voxelpreview';req(path.is_dir()and not path.is_symlink(),'exact source folder')
 files={f.name:f for f in path.iterdir()};req(len(prior)==61 and len(files)==73 and set(files)==set(prior)|NEW and not set(prior)&NEW,'old61+12 new exact Java files')
 data=gate.p.read(a.integration,65536);req(gate.sha(data)==PROVISIONAL_REPORT_SHA,'reviewed Activity integration report pin');report=gate.p.loads(data)
 req(set(report['added'])==NEW and set(report['replaced'])==CHANGED and set(report['sha256'])==NEW|CHANGED and report['unchanged_version']is True and report['manifest_activity']==gate.NEW_ACTIVITY,'exact approved source delta')
 req(not a.snapshot.exists(),'fresh independent source snapshot');a.snapshot.mkdir(parents=True)
 for name,f in sorted(files.items()):
  req(f.is_file()and not f.is_symlink() and stat.S_ISREG(f.stat().st_mode),'regular exact source');b=gate.p.read(f,1024*1024);req(b'\0'not in b,'bounded source text');b.decode('utf-8')
  if name in NEW|CHANGED:req(gate.sha(b)==report['sha256'][name],'reviewed added/changed source digest '+name)
  else:req(hashlib.sha1(b'blob '+str(len(b)).encode()+b'\0'+b).hexdigest()==prior[name],'old unmodified source '+name)
  (a.snapshot/name).write_bytes(b)
 manifest=gate.p.read(a.android/'AndroidManifest.xml',65536);req(gate.sha(manifest)==report['manifest_sha256']=='7622c27b0a13dfc22e280d88a6658c6197fb04238fbd19d58967b6a05d6264ea','approved exact manifest source bytes')
 req(manifest.count(b'android:versionCode="22"')==manifest.count(b'android:versionName="0.22.0"')==1,'pre-bump version22')
 after=manifest.replace(b'android:versionCode="22"',b'android:versionCode="23"').replace(b'android:versionName="0.22.0"',b'android:versionName="0.23.0"')
 gate.source_manifest_pair(gate.p.git(a.repo,'show',OLD+':'+MAN),after);(a.snapshot/'AndroidManifest.xml').write_bytes(after)
 gate.binder_source((a.snapshot/'EditableScene3DPreview.java').read_bytes())
 print(json.dumps({'status':'ok','scope':'exact_reviewed_provisional_ui_sources_independent_snapshot','source_count':73,'prior_unchanged':58,'added':12,'changed':3,'integration_report_sha256':PROVISIONAL_REPORT_SHA,'manifest23_sha256':gate.sha(after),'java_source_sha256':{n:gate.sha((a.snapshot/n).read_bytes())for n in sorted(files)}},indent=2,sort_keys=True))
if __name__=='__main__':main()
