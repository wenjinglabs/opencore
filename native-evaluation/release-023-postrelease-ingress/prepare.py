#!/usr/bin/env python3
"""Generate exact postrelease 0.23 Worker/test and optional simulated transport
patches in fresh scratch; no production edits or network/deploy.
"""
import argparse,difflib,hashlib,json,shutil,sys
from pathlib import Path
R=Path(__file__).resolve().parent;N=R.parent;REPO=N.parent
SCHEMA=N/'native-preview-telemetry/src/schema.mjs';SHA='7ca24eec8032aeaf59233c95130785e2acb39c9491f0be1c442f1e5880911597';WORKER='c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc';MIGRATION='91980b1815290c4ac585e70fdecacd3d398b72f4fb1b3709bb6210cb9cad26f3'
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
def schema(s):return rg(s,"'0.22.0'].includes(","'0.22.0','0.23.0'].includes(",4)
def worker_test(s):
 # Existing tests are made explicit postrelease .23; older exact source is
 # separately retained by dual-state test, never weakened with regex accept.
 s=once(s," for(const version of ['unknown','0.23.0','0.22','0.22.0-beta','0.22.0\\n','9.9.9']){",''' const released23=JSON.parse(fixture('snapshot023.json'));assert.equal(released23.app_version,'0.23.0');
 validateSnapshot(released23);assert.equal((await post(env,wrap(released23))).status,200);
 assert.equal((await post(env,{...wrap(released23),app_version:'0.22.0'})).status,400);
 for(const version of ['unknown','0.24.0','0.23','0.23.0-beta','0.23.0\\n','9.9.9']){''')
 s=once(s,'assert.equal(rows(db),6+filenames.length);','assert.equal(rows(db),7+filenames.length);')
 s=once(s,"test('exact 0.18/0.19/0.20/0.21/0.22 encoder and independent Python replay parity'", "test('exact 0.18/0.19/0.20/0.21/0.22/0.23 encoder and independent Python replay parity'")
 s=once(s,"['018','019','020','021','022'])for(const mode", "['018','019','020','021','022','023'])for(const mode")
 s=once(s,"(['021','022'].includes(version)?'-local':'')", "(['021','022','023'].includes(version)?'-local':'')")
 old=''' let nativeReports=0;
 if(existsSync(join(dir,'corpus-reports'))){
  for(const f of readdirSync(join(dir,'corpus-reports')).filter(x=>x.endsWith('.json'))){
   const p=JSON.parse(fixture('corpus-reports/'+f));assert.equal(p.app_version,'0.22.0');assert.equal(p.report_valid,true);
   validateReplay(p);assert.equal((await post(env,wrap(p))).status,200);
   assert.equal((await post(env,wrap({...p,app_version:'0.23.0'}))).status,400);
   assert.equal((await post(env,{...wrap(p),app_version:"0.21.0"})).status,400);
   for(const v of ["0.22","0.22.0-beta","0.22.0\\n"])assert.equal((await post(env,wrap({...p,app_version:v}))).status,400);
   nativeReports++;
  }
  assert.equal(nativeReports,6);
  console.log('exact actual combined 0.22 host JNI/EGL corpus terminal reports accepted: '+nativeReports);
 }
 assert.equal(rows(db),5*modes.length+nativeReports);db.close();'''
 new=''' let nativeReports=0;
 for(const [folder,version] of [['corpus-reports','0.22.0'],['corpus-reports-023','0.23.0']])if(existsSync(join(dir,folder))){
  for(const f of readdirSync(join(dir,folder)).filter(x=>x.endsWith('.json'))){
   const p=JSON.parse(fixture(folder+'/'+f));assert.equal(p.app_version,version);assert.equal(p.report_valid,true);
   validateReplay(p);assert.equal((await post(env,wrap(p))).status,200);
   assert.equal((await post(env,wrap({...p,app_version:'0.24.0'}))).status,400);
   assert.equal((await post(env,{...wrap(p),app_version:"0.21.0"})).status,400);
   for(const v of ["0.23","0.23.0-beta","0.23.0\\n"])assert.equal((await post(env,wrap({...p,app_version:v}))).status,400);
   nativeReports++;
  }
 }
 if(existsSync(join(dir,'corpus-reports'))){assert.equal(nativeReports,12);console.log('exact actual combined prior .22 + released .23 host corpus terminal reports accepted: '+nativeReports);}
 assert.equal(rows(db),6*modes.length+nativeReports);db.close();'''
 s=once(s,old,new)
 for kind,payload in [('feedback',"{category:'other',code:'other'}"),('crash',"{component:'diagnostics',error_code:'prior_run_unclean',fatal:false}")]:
  a=f" assert.equal((await post(env,event('{kind}',{payload},'0.23.0'))).status,400);"
  s=once(s,a,a.replace('status,400','status,200')+'\n'+a.replace("'0.23.0'","'0.24.0'"))
 s=once(s,"test('actual six released versions accepted, candidate .23 and owned EGL refused',async()=>{\n const {db,env}=dbEnv(),counts=new Map();let candidate23=0;", "test('actual seven released versions accepted, future .24 and owned EGL refused',async()=>{\n const {db,env}=dbEnv(),counts=new Map();")
 s=once(s,"  if(e.app_version==='0.23.0'){assert.throws(()=>validate(e));assert.equal((await post(env,line)).status,400);candidate23++;continue;}\n",'')
 s=once(s,"['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0'].includes(e.app_version)","['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0'].includes(e.app_version)")
 s=once(s,"for(const version of ['0.23.0','0.22','0.22.0-beta','0.22.0\\n','0.21.0-beta'])", "for(const version of ['0.24.0','0.23','0.23.0-beta','0.23.0\\n','0.21.0-beta'])")
 s=once(s,"['0.21.0',14],['0.22.0',14]]);", "['0.21.0',14],['0.22.0',14],['0.23.0',14]]);")
 s=once(s,"for(const version of ['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0'])", "for(const version of ['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0','0.24.0'])")
 s=once(s,"assert.equal(candidate23,14);assert.equal(rows(db),84);db.close();", "assert.equal(rows(db),98);db.close();")
 s=once(s,"84 actual canonical Java coded envelopes incl14 exact 0.22, 14 actual .23 denied, exact duplicate ACKs; '+owned.length*7+' owned EGL report envelope refusals", "98 actual canonical Java coded envelopes incl14 exact 0.23, exact duplicate ACKs; '+owned.length*8+' owned EGL report envelope refusals")
 return s

def snapshot_test(s):
 s=once(s,'exact six released versions','exact seven released versions');s=once(s,'"0.21.0","0.22.0")','"0.21.0","0.22.0","0.23.0")');return once(s,'"0.22.0","0.23.0"]:', '"0.22.0","0.23.0","0.24.0"]:')
def replay_test(s):
 s=once(s,'0.18/0.19/0.20/0.21/0.22 synthetic','0.18/0.19/0.20/0.21/0.22/0.23 synthetic')
 s=once(s,'("0.18.0","0.19.0","0.20.0","0.21.0","0.22.0")','("0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0")')
 s=once(s,'+sorted(root.glob("replay022-local-*.json"))','+sorted(root.glob("replay022-local-*.json"))+sorted(root.glob("replay023-local-*.json"))')
 s=once(s,'assert len(files)==40','assert len(files)==48')
 s=once(s,'"0.22.0","0.23.0"]','"0.22.0","0.23.0","0.24.0"]')
 s=once(s,'json.loads((root/"replay022-local-partial.json").read_text())):', 'json.loads((root/"replay022-local-partial.json").read_text()),json.loads((root/"replay023-local-valid.json").read_text()),json.loads((root/"replay023-local-prescope-start_proof.json").read_text()),json.loads((root/"replay023-local-partial.json").read_text())):')
 return s

def runner(s):
 s=once(s,'"$source/triage/Snapshot022LocalFixtures.java"','"$source/triage/Snapshot022LocalFixtures.java" "$source/triage/Snapshot023LocalFixtures.java"')
 s=once(s,'java -cp "$out/snap" io.opencore.voxelpreview.Snapshot022LocalFixtures > "$out/snapshot022.json"','java -cp "$out/snap" io.opencore.voxelpreview.Snapshot022LocalFixtures > "$out/snapshot022.json"\njava -cp "$out/snap" io.opencore.voxelpreview.Snapshot023LocalFixtures > "$out/snapshot023.json"')
 s=once(s,'python3 -B "$here/snapshot_parity.py" "$out/snapshot022.json" "$source/triage" >> "$out/snapshot-cases.ndjson"','python3 -B "$here/snapshot_parity.py" "$out/snapshot022.json" "$source/triage" >> "$out/snapshot-cases.ndjson"\npython3 -B "$here/snapshot_parity.py" "$out/snapshot023.json" "$source/triage" >> "$out/snapshot-cases.ndjson"')
 s=once(s,'"$source/triage/Replay022LocalFixtures.java"','"$source/triage/Replay022LocalFixtures.java" "$source/triage/Replay023LocalFixtures.java"')
 s=once(s,'  java -cp "$out/staged" io.opencore.voxelpreview.Replay022LocalFixtures "$mode" > "$out/replay022-local-$mode.json"','  java -cp "$out/staged" io.opencore.voxelpreview.Replay022LocalFixtures "$mode" > "$out/replay022-local-$mode.json"\n  java -cp "$out/staged" io.opencore.voxelpreview.Replay023LocalFixtures "$mode" > "$out/replay023-local-$mode.json"')
 s=once(s,'  mkdir "$out/corpus" "$out/corpus-reports"','  mkdir "$out/corpus" "$out/corpus-reports" "$out/corpus-reports-023"')
 s=once(s,'  python3 -B "$corpus/validate-corpus-reports.py" 0.22.0 "$corpus/plans-022" "$out/corpus-reports"','''  python3 -B "$corpus/validate-corpus-reports.py" 0.22.0 "$corpus/plans-022" "$out/corpus-reports"
  EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$HOST_JNI_DIR" -cp "$out/corpus:$HOST_JNI_DIR/classes" io.opencore.voxelpreview.CorpusTest 0.23.0 "$out/corpus-reports-023" "$corpus/plans-023/"*.json
  python3 -B "$corpus/validate-corpus-reports.py" 0.23.0 "$corpus/plans-023" "$out/corpus-reports-023"''')
 # Keep exact prior schema optional positive controls, but use released .22
 # and candidate .23; both host versions were generated above.
 start=s.index('# Optional local post-release proof against the exact prior schema.')
 end=s.index('NATIVE_PREVIEW_SYNTHETIC_FIXTURES="$out" node --test',start)
 old=s[start:end]
 new=old.replace('existing 0.21 positive','existing 0.22 positive').replace("needle=\"'0.21.0'].includes(\"", "needle=\"'0.22.0'].includes(\"").replace("\"'0.21.0','0.22.0'].includes(\"", "\"'0.22.0','0.23.0'].includes(\"").replace('snapshot021.json','snapshot022.json').replace('replay021-local-valid.json','replay022-local-valid.json')
 # Candidate side selectors shift .22->.23 only, positive controls stay .22.
 new=new.replace("const snap=read('snapshot022.json');assert.equal(snap.app_version,'0.22.0');", "const snap=read('snapshot023.json');assert.equal(snap.app_version,'0.23.0');").replace('/^replay022-local-','/^replay023-local-').replace("assert.equal(p.app_version,'0.22.0');assert(denied", "assert.equal(p.app_version,'0.23.0');assert(denied").replace("join(dir,'corpus-reports');", "join(dir,'corpus-reports-023');").replace("read('corpus-reports/'+f)","read('corpus-reports-023/'+f)").replace("if(e.app_version==='0.21.0')", "if(e.app_version==='0.22.0')").replace("if(e.app_version==='0.22.0'){assert(", "if(e.app_version==='0.23.0'){assert(").replace('denied 0.22 snapshot','denied 0.23 snapshot').replace('0.21 positive controls','0.22 positive controls')
 s=s[:start]+new+s[end:]
 return s

def transport(s):return once(s,'||"0.22.0".equals(version);','||"0.22.0".equals(version)||"0.23.0".equals(version);')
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
