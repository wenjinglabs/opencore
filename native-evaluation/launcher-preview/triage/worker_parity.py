#!/usr/bin/env python3
"""Compare local validator admission with the actual Worker schema, synthetic fixtures only."""
import json, pathlib, subprocess
import test_triage as f
import triage as t
events=[f.perf(s,p) for s in ('padding','sides') for p in ('quick','full')]
events += [f.perf(thermal=(None,2)),f.feedback('Synthetic text only.'),f.feedback('小屋里的模拟帧时间异常'),f.feedback('a'*39),f.crash(),f.crash('prior_run_unclean','diagnostics')]
for bad in ['call 01234567890','token: abc','file:///home/demo','/etc/passwd','https://example.invalid','demo@example.invalid','x'*40,'bidi\u202e','abc\u0007','']:
    events.append(f.feedback(bad))
for mutate in [lambda e:e.update(app_version='0.2.0'),lambda e:e['payload'].update(thermal_end=7),lambda e:e['payload'].update(thermal_end=True),lambda e:e['payload'].update(thermal_start=1.0),lambda e:e['payload']['benchmark'].update(elapsed_wall_ms=86400001),lambda e:e['payload']['benchmark'].update(target_os='linux'),lambda e:e['payload']['benchmark']['results'][0]['samples'][0].update(a_ns=2**53),lambda e:e['payload']['benchmark']['results'][0].update(output_digest_hex='0'*16),lambda e:e['payload']['benchmark']['results'].pop()]:
    x=f.perf();mutate(x);events.append(x)
for mutate in [lambda e:e['payload'].update(fatal=False),lambda e:e['payload'].update(error_code='native_signal'),lambda e:e['payload'].update(stack='synthetic')]:
    x=f.crash();mutate(x);events.append(x)
local=[]
for e in events:
    try:t.validate_event(e);local.append(True)
    except ValueError:local.append(False)
w=pathlib.Path(__file__).resolve().parents[1]/'server'/'src'/'schema.mjs'
prog='''import {strictJSON,validate} from '''+json.dumps(w.as_uri())+'''; let all="";for await(const x of process.stdin)all+=x;let got=JSON.parse(all).map(s=>{try{validate(strictJSON(s));return true}catch{return false}});console.log(JSON.stringify(got));'''
p=subprocess.run(['node','--input-type=module','-e',prog],input=json.dumps([json.dumps(e,allow_nan=False) for e in events]),capture_output=True,text=True,check=True,timeout=30)
server=json.loads(p.stdout)
assert server==local,[(i,a,b) for i,(a,b) in enumerate(zip(server,local)) if a!=b]
print(f"PASS {len(events)} Worker/local admission decisions identical ({sum(local)} accepted, {len(events)-sum(local)} rejected); no server/network calls")
