#!/usr/bin/env python3
"""Exact final committed 73 Android Java source bytes, independent review pin.
No build, signing, artifact mutation, network or repo write.
"""
import argparse,json,re,hashlib
from pathlib import Path
import gate
ROOT=Path(__file__).resolve().parent
LIST=ROOT.parent/'release-023-class-allowlist/reviewed-sources.sha256'
LIST_SHA='292982ef56030af3b05c30944923efb8a188f5b62042d8559ca085efd89b7a58'
COMMIT='6cf9ad3f26fde5bed134ab840fdb143cdd66a192';TREE='138f92a72fa4a4091a1fd039cd8a8a9d9ec3fe4d'
PREFIX='native-evaluation/voxel-opt/android/src/';MAN='native-evaluation/voxel-opt/android/AndroidManifest.xml'
def main():
 p=argparse.ArgumentParser();p.add_argument('--repo',type=Path,required=True);a=p.parse_args();req=gate.req;g=gate.p.git
 req(g(a.repo,'rev-parse',COMMIT+'^{tree}').decode().strip()==TREE,'exact selected candidate source tree')
 data=gate.p.read(LIST,65536);req(gate.sha(data)==LIST_SHA,'independently reviewed final source-hash list exact')
 records={}
 for l in data.decode('ascii').splitlines():
  m=re.fullmatch(r'([0-9a-f]{64})  (io/opencore/voxelpreview/[A-Za-z0-9]+\.java)',l);req(m is not None and m[2]not in records,'exact source hash line');records[m[2]]=m[1]
 req(len(records)==73,'exact73 reviewed sources')
 tree={}
 for row in g(a.repo,'ls-tree','-r','-z',COMMIT,'--',PREFIX).split(b'\0'):
  if not row:continue
  meta,name=row.split(b'\t',1);mode,kind,oid=meta.split();name=name.decode();req(mode==b'100644'and kind==b'blob'and name.startswith(PREFIX),'exact committed Java source regular file');tree[name[len(PREFIX):]]=oid.decode()
 req(set(tree)==set(records),'committed source set exactly reviewed73')
 total=0
 for name,pin in records.items():
  b=g(a.repo,'show',COMMIT+':'+PREFIX+name);req(0<len(b)<=1024*1024 and b'\0'not in b and gate.sha(b)==pin,'exact reviewed committed source '+name);b.decode('utf-8');total+=len(b)
  req(hashlib.sha1(b'blob '+str(len(b)).encode()+b'\0'+b).hexdigest()==tree[name],'source Git blob identity')
 manifest=g(a.repo,'show',COMMIT+':'+MAN);old_manifest=g(a.repo,'show',gate.old.LOCAL+':'+MAN);gate.source_manifest_pair(old_manifest,manifest)
 gate.binder_source(g(a.repo,'show',COMMIT+':'+PREFIX+'io/opencore/voxelpreview/EditableScene3DPreview.java'))
 gate.ingress_unchanged(a.repo,COMMIT);delta=g(a.repo,'diff-tree','--no-commit-id','--name-only','-r',COMMIT).splitlines();req(len(delta)==54,'exact candidate commit tracked change count')
 print(json.dumps({'status':'ok','source_commit':COMMIT,'tree':TREE,'reviewed_source_hash_list_sha256':LIST_SHA,'exact_java_sources':len(records),'java_text_bytes':total,'manifest_sha256':gate.sha(manifest),'binder_sha256':gate.sha(gate.expected_binder()),'commit_changed_paths':len(delta),'released_worker_unchanged':True},indent=2,sort_keys=True))
if __name__=='__main__':main()
