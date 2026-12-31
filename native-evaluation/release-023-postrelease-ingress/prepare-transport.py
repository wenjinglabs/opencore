#!/usr/bin/env python3
"""Optional standalone offline simulation patch only. No Android or HTTP."""
import argparse,difflib,hashlib,json,shutil
from pathlib import Path
R=Path(__file__).resolve().parent;N=R.parent;D=N/'native-preview-report-transport'
def sha(b):return hashlib.sha256(b).hexdigest()
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit('exact transport anchor failed '+a[:70])
 return s.replace(a,b)
def policy(s):return once(s,'||"0.22.0".equals(version);','||"0.22.0".equals(version)||"0.23.0".equals(version);')
def test(s):
 s=once(s,'"0.21.0","0.22.0"})check(policy(version).configured());','"0.21.0","0.22.0","0.23.0"})check(policy(version).configured());')
 s=once(s,'null,"","0.23.0","0.22","0.22.0-beta","0.22.0\\n"','null,"","0.24.0","0.23","0.23.0-beta","0.23.0\\n"')
 needle='        check(!denied23.enabled()&&!denied23.select(next22)&&!denied23.select(feedback("0.23.0"))&&denied23.preview()==null&&denied23.submit(null)==null);'
 return once(s,needle,needle+'''
        // Explicitly reviewed offline simulated release0.23, same reserved
        // synthetic endpoint only; no new transport capability or HTTP code.
        check(!Policy.offlineFixture(false,DEST,"0.23.0").configured());
        ManualFeedback.Event event23=feedback("0.23.0");
        ManualReportTransport off23=new ManualReportTransport(Policy.disabled(),"0.23.0",t);off23.foreground(true);
        check(!off23.enabled()&&!off23.select(event23)&&off23.preview()==null);
        ManualReportTransport g23=new ManualReportTransport(policy("0.23.0"),"0.23.0",t);g23.foreground(true);
        check(g23.enabled()&&!g23.select(next22)&&!g23.select(current));
        check(!g23.select(ManualFeedback.crash("0.23.0",ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.JAVA_UNCAUGHT).confirm()));
        check(!g23.select(ManualFeedback.crash("0.23.0",ManualFeedback.Component.LAUNCHER,ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN).confirm()));
        for(ManualFeedback.Feedback f:ManualFeedback.Feedback.values())check(g23.select(ManualFeedback.feedback("0.23.0",f).confirm()));
        check(g23.select(event23));outcome(g23,exchange(g23,queue(g23,event23),event23,ackResponse(event23,"accepted")),Outcome.ACCEPTED);
        check(!g23.select(event23));ManualFeedback.Event marker23=marker("0.23.0");check(g23.select(marker23));
        outcome(g23,exchange(g23,queue(g23,marker23),marker23,reply(503,DEST,false,MIME,null,"{\\"status\\":\\"rejected\\"}")),Outcome.RETRYABLE);
        check(g23.hasRetryDraft());outcome(g23,exchange(g23,queue(g23,marker23),marker23,ackResponse(marker23,"duplicate")),Outcome.DUPLICATE);check(!g23.select(marker23));
        ManualReportTransport future24=new ManualReportTransport(policy("0.23.0"),"0.24.0",t);future24.foreground(true);
        check(!future24.enabled()&&!future24.select(marker23)&&future24.preview()==null&&future24.submit(null)==null);''')
def fixture(s):
 s=once(s,'"0.21.0","0.22.0"}){','"0.21.0","0.22.0","0.23.0"}){')
 return once(s,'n!=50||accepted!=12||duplicate!=12||conflict!=12||retry!=12||rejected!=2','n!=58||accepted!=14||duplicate!=14||conflict!=14||retry!=14||rejected!=2')
def node(s):
 s=once(s,'assert.equal(rows.length,12);','assert.equal(rows.length,14);')
 s=once(s,'const binding={prepare(sql){const stmt=', 'let dbOps=0;const binding={prepare(sql){dbOps++;const stmt=')
 s=once(s,'    const r=await worker.fetch(request,env);','    const before=dbOps;const r=await worker.fetch(request,env);')
 s=once(s,'    assert.equal(r.status,status);','    assert.equal(r.status,status);if(status===400||status===503)assert.equal(dbOps,before);')
 s=once(s,"'0.21.0','0.22.0'].includes(e.app_version)", "'0.21.0','0.22.0','0.23.0'].includes(e.app_version)")
 s=once(s,"future.app_version='0.23.0'", "future.app_version='0.24.0'")
 s=once(s,"app_version:'0.22.0',payload:report", "app_version:'0.23.0',payload:report")
 s=once(s,"get().n,12);", "get().n,14);")
 return s
p=argparse.ArgumentParser();p.add_argument('out',type=Path);a=p.parse_args();o=a.out.resolve();assert not o.exists();o.mkdir(parents=True)
patch=[];pins={}
for name,f in [('ManualReportTransport.java',policy),('ManualReportTransportTest.java',test),('WorkerAckFixture.java',fixture),('worker-ack-local.mjs',node)]:
 path=D/name;old=path.read_text();new=f(old);q=o/name;q.write_text(new);rel='native-evaluation/native-preview-report-transport/'+name
 patch.extend(difflib.unified_diff(old.splitlines(True),new.splitlines(True),'a/'+rel,'b/'+rel));pins[rel]=[sha(path.read_bytes()),sha(q.read_bytes())]
(o/'transport.patch').write_text(''.join(patch));print(json.dumps({'scope':'standalone_offline_simulation_exact_one_version_literal_policy_only','changed_paths':pins},indent=2,sort_keys=True))
