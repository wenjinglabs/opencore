#!/usr/bin/env python3
"""Generate exact postrelease 0.24 Worker/test and optional simulated transport
patches in fresh scratch; no production edits or network/deploy.
"""
import argparse,difflib,hashlib,json,shutil,sys
from pathlib import Path
R=Path(__file__).resolve().parent;N=R.parent;REPO=N.parent
SCHEMA=N/'native-preview-telemetry/src/schema.mjs';SHA='4734a5c30cef987cf57a198cfc25f5b41116ee04f70597cfb9780240e7faf1dd';WORKER='c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc';MIGRATION='91980b1815290c4ac585e70fdecacd3d398b72f4fb1b3709bb6210cb9cad26f3'
def sha(b):return hashlib.sha256(b).hexdigest()
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit('exact patch anchor failed: '+a[:95])
 return s.replace(a,b)
def rg(s,a,b,n):
 if s.count(a)!=n:raise SystemExit('exact patch repeated anchor failed: '+a[:95]+' count='+str(s.count(a)))
 return s.replace(a,b)
def change(path,fn,out,patch):
 p=REPO/path;a=p.read_text();b=fn(a);assert a!=b
 dst=out/path;dst.parent.mkdir(parents=True,exist_ok=True);dst.write_text(b)
 patch.extend(difflib.unified_diff(a.splitlines(True),b.splitlines(True),'a/'+path,'b/'+path))
 return sha(p.read_bytes()),sha(dst.read_bytes())
def schema(s):return rg(s,"'0.23.0'].includes(","'0.23.0','0.24.0'].includes(",4)
def worker_test(s):
 start=s.index(' const released23=')
 stop=s.index(' for(const version',start)
 old=s[start:stop]
 new=old.replace('0.22.0','0.23.0').replace('0.23.0','0.24.0',2).replace('released23','released24').replace('snapshot023','snapshot024')
 # Correct inner/outer mismatch explicitly: clone prior before shifting.
 new=old.replace('0.23.0','0.24.0').replace('0.22.0','0.23.0').replace('released23','released24').replace('snapshot023','snapshot024')
 s=s[:stop]+new+s[stop:]
 s=once(s,"['unknown','0.24.0','0.23','0.23.0-beta','0.23.0\\n','9.9.9']", "['unknown','0.25.0','0.24','0.24.0-beta','0.24.0\\n','9.9.9']")
 s=once(s,'rows(db),7+filenames.length','rows(db),8+filenames.length')
 s=once(s,"exact 0.18/0.19/0.20/0.21/0.22/0.23 encoder","exact 0.18/0.19/0.20/0.21/0.22/0.23/0.24 encoder")
 s=once(s,"['018','019','020','021','022','023']","['018','019','020','021','022','023','024']")
 s=once(s,"['021','022','023'].includes(version)","['021','022','023','024'].includes(version)")
 s=once(s,"['corpus-reports-023','0.23.0']]", "['corpus-reports-023','0.23.0'],['corpus-reports-024','0.24.0']]")
 s=once(s,"wrap({...p,app_version:'0.24.0'})","wrap({...p,app_version:'0.25.0'})")
 s=once(s,'["0.23","0.23.0-beta","0.23.0\\n"]','["0.24","0.24.0-beta","0.24.0\\n"]')
 s=once(s,"nativeReports,12);console.log('exact actual combined prior .22 + released .23 host corpus terminal reports accepted: '", "nativeReports,18);console.log('exact actual combined prior .22/.23 + released .24 host corpus terminal reports accepted: '")
 s=once(s,'rows(db),6*modes.length','rows(db),7*modes.length')
 for kind,payload in [('feedback',"{category:'other',code:'other'}"),('crash',"{component:'diagnostics',error_code:'prior_run_unclean',fatal:false}")]:
  a=f" assert.equal((await post(env,event('{kind}',{payload},'0.24.0'))).status,400);"
  s=once(s,a,a.replace('status,400','status,200')+'\n'+a.replace("'0.24.0'","'0.25.0'"))
 s=once(s,"actual seven released versions accepted, future .24 and owned EGL refused","actual eight released versions accepted, future .25 and owned EGL refused")
 s=once(s,";let candidate24=0;",";")
 s=once(s,"  if(e.app_version==='0.24.0'){assert.throws(()=>validate(e));assert.equal((await post(env,line)).status,400);candidate24++;continue;}\n","")
 s=once(s,"'0.23.0'].includes(e.app_version)","'0.23.0','0.24.0'].includes(e.app_version)")
 s=once(s,"['0.24.0','0.23','0.23.0-beta','0.23.0\\n','0.21.0-beta']","['0.25.0','0.24','0.24.0-beta','0.24.0\\n','0.21.0-beta']")
 s=once(s,"['0.23.0',14]]);","['0.23.0',14],['0.24.0',14]]);")
 s=once(s,"'0.23.0','0.24.0']){","'0.23.0','0.24.0','0.25.0']){")
 s=once(s,"assert.equal(candidate24,14);assert.equal(rows(db),98);","assert.equal(rows(db),112);")
 s=once(s,"98 actual canonical Java coded envelopes incl14 exact 0.23, 14 actual .24 denied, exact duplicate ACKs; '+owned.length*8","112 actual canonical Java coded envelopes incl14 exact 0.24, exact duplicate ACKs; '+owned.length*9")
 return s
def snapshot_test(s):
 s=once(s,'exact seven released versions','exact eight released versions');s=once(s,'"0.22.0","0.23.0")','"0.22.0","0.23.0","0.24.0")');return once(s,'"0.23.0","0.24.0"]:', '"0.23.0","0.24.0","0.25.0"]:')
def replay_test(s):
 s=once(s,'0.18/0.19/0.20/0.21/0.22/0.23 synthetic','0.18/0.19/0.20/0.21/0.22/0.23/0.24 synthetic')
 s=once(s,'"0.22.0","0.23.0")','"0.22.0","0.23.0","0.24.0")')
 s=once(s,'+sorted(root.glob("replay023-local-*.json"))','+sorted(root.glob("replay023-local-*.json"))+sorted(root.glob("replay024-local-*.json"))')
 s=once(s,'assert len(files)==48','assert len(files)==56')
 s=once(s,'"0.23.0","0.24.0"]','"0.23.0","0.24.0","0.25.0"]')
 s=once(s,'json.loads((root/"replay023-local-partial.json").read_text())):', 'json.loads((root/"replay023-local-partial.json").read_text()),json.loads((root/"replay024-local-valid.json").read_text()),json.loads((root/"replay024-local-prescope-start_proof.json").read_text()),json.loads((root/"replay024-local-partial.json").read_text())):')
 return s
def runner(s):
 for n in ('Snapshot','Replay'):
  a='"$source/triage/'+n+'023LocalFixtures.java"'
  s=once(s,a,a+' '+a.replace('023','024'))
 for a in ('java -cp "$out/snap" io.opencore.voxelpreview.Snapshot023LocalFixtures > "$out/snapshot023.json"', 'python3 -B "$here/snapshot_parity.py" "$out/snapshot023.json" "$source/triage" >> "$out/snapshot-cases.ndjson"', '  java -cp "$out/staged" io.opencore.voxelpreview.Replay023LocalFixtures "$mode" > "$out/replay023-local-$mode.json"'):
  s=once(s,a,a+'\n'+a.replace('023','024'))
 s=once(s,'mkdir "$out/corpus" "$out/corpus-reports" "$out/corpus-reports-023"','mkdir "$out/corpus" "$out/corpus-reports" "$out/corpus-reports-023" "$out/corpus-reports-024"')
 start=s.index('  EGL_PLATFORM',s.index('  python3 -B "$corpus/validate-corpus-reports.py" 0.22.0'))
 stop=s.index('\nfi',start)
 a=s[start:stop];s=s[:stop]+'\n'+a.replace('0.23.0','0.24.0').replace('-023','-024')+s[stop:]
 start=s.index('# Optional local post-release proof against the exact prior schema.')
 stop=s.index('NATIVE_PREVIEW_SYNTHETIC_FIXTURES="$out" node --test',start)
 a=s[start:stop]
 # Shift all versioned fixture paths and literal versions in the exact old-state proof.
 b=a.replace('0.23','@NEXT@').replace('0.22','0.23').replace('@NEXT@','0.24').replace('023','@NEXT@').replace('022','023').replace('@NEXT@','024')
 s=s[:start]+b+s[stop:]
 return s
def main():
 p=argparse.ArgumentParser();p.add_argument('out',type=Path);a=p.parse_args();o=a.out.resolve();assert not o.exists();o.mkdir(parents=True)
 assert sha(SCHEMA.read_bytes())==SHA and sha((SCHEMA.parent/'worker.mjs').read_bytes())==WORKER and sha((N/'native-preview-telemetry/migrations/0001_native_preview.sql').read_bytes())==MIGRATION
 # Separate old/new exact Worker copies for dual-state request tests.
 for state in ('candidate','released'):
  d=o/state;d.mkdir();shutil.copyfile(SCHEMA.parent/'worker.mjs',d/'worker.mjs')
  text=SCHEMA.read_text();(d/'schema.mjs').write_text(text if state=='candidate'else schema(text))
  shutil.copyfile(N/'native-preview-telemetry/migrations/0001_native_preview.sql',d/'migration.sql')
 base='native-evaluation/native-preview-telemetry/';targets={base+'src/schema.mjs':schema,base+'test/worker.test.mjs':worker_test,base+'test/snapshot_parity.py':snapshot_test,base+'test/replay_parity.py':replay_test,base+'test/run-local.sh':runner}
 patch=[];pins={path:change(path,fn,o/'staged',patch)for path,fn in targets.items()};(o/'worker.patch').write_text(''.join(patch))
 # Add actual postrelease report tests without modifying signed app sources.
 print(json.dumps({'schema_before':SHA,'schema_after':sha((o/'released/schema.mjs').read_bytes()),'worker_unchanged':WORKER,'migration_unchanged':MIGRATION,'changed_paths':pins,'scope':'source_only_exact_four_version_literals_and_tests'},indent=2,sort_keys=True))
if __name__=='__main__':main()
