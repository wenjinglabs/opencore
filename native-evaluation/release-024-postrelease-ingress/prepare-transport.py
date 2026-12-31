#!/usr/bin/env python3
"""Optional standalone offline simulation patch only. No Android or HTTP."""
import argparse,difflib,hashlib,json,shutil
from pathlib import Path
R=Path(__file__).resolve().parent;N=R.parent;D=N/'native-preview-report-transport'
def sha(b):return hashlib.sha256(b).hexdigest()
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit('exact transport anchor failed '+a[:70])
 return s.replace(a,b)
def policy(s):return once(s,'||"0.23.0".equals(version);','||"0.23.0".equals(version)||"0.24.0".equals(version);')
def test(s):
 s=once(s,'"0.22.0","0.23.0"})check(policy(version).configured());','"0.22.0","0.23.0","0.24.0"})check(policy(version).configured());')
 s=once(s,'null,"","0.24.0","0.23","0.23.0-beta","0.23.0\\n"','null,"","0.25.0","0.24","0.24.0-beta","0.24.0\\n"')
 a=s.index('        // Explicitly reviewed offline simulated release0.23')
 b=s.index('\n    }',a)
 text=s[a:b]
 new=text.replace('0.24','@NEXT@').replace('0.23','0.24').replace('@NEXT@','0.25').replace('future24','future25').replace('g23','g24').replace('event23','event24').replace('off23','off24').replace('marker23','marker24').replace('next22','marker23').replace('check(!future25.select(feedback("0.25.0")));','')
 return s[:b]+'\n'+new+s[b:]
def fixture(s):
 s=once(s,'"0.22.0","0.23.0"}){','"0.22.0","0.23.0","0.24.0"}){')
 return once(s,'n!=58||accepted!=14||duplicate!=14||conflict!=14||retry!=14||rejected!=2','n!=66||accepted!=16||duplicate!=16||conflict!=16||retry!=16||rejected!=2')
def node(s):
 s=once(s,'assert.equal(rows.length,14);','assert.equal(rows.length,16);')
 s=once(s,"'0.22.0','0.23.0'].includes(e.app_version)", "'0.22.0','0.23.0','0.24.0'].includes(e.app_version)")
 s=once(s,"future.app_version='0.24.0'", "future.app_version='0.25.0'")
 s=once(s,"app_version:'0.23.0',payload:report", "app_version:'0.24.0',payload:report")
 s=once(s,"get().n,14);", "get().n,16);")
 return s
p=argparse.ArgumentParser();p.add_argument('out',type=Path);a=p.parse_args();o=a.out.resolve();assert not o.exists();o.mkdir(parents=True)
patch=[];pins={}
for name,f in [('ManualReportTransport.java',policy),('ManualReportTransportTest.java',test),('WorkerAckFixture.java',fixture),('worker-ack-local.mjs',node)]:
 path=D/name;old=path.read_text();new=f(old);q=o/name;q.write_text(new);rel='native-evaluation/native-preview-report-transport/'+name
 patch.extend(difflib.unified_diff(old.splitlines(True),new.splitlines(True),'a/'+rel,'b/'+rel));pins[rel]=[sha(path.read_bytes()),sha(q.read_bytes())]
(o/'transport.patch').write_text(''.join(patch));print(json.dumps({'scope':'standalone_offline_simulation_exact_one_version_literal_policy_only','changed_paths':pins},indent=2,sort_keys=True))
