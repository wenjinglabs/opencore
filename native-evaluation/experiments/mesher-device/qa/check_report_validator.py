#!/usr/bin/env python3
"""Adversarial replay only; constructed JSON reports do NOT prove phone execution."""
import argparse, copy, json, pathlib, subprocess, sys, tempfile
p=argparse.ArgumentParser()
p.add_argument("validator",type=pathlib.Path);p.add_argument("host_report",type=pathlib.Path)
p.add_argument("--hardened",action="store_true")
a=p.parse_args()
base=json.loads(a.host_report.read_text()); valid=copy.deepcopy(base)
valid.update(target_arch="aarch64", target_os="android")
def mut(*paths):
    q=copy.deepcopy(valid)
    for path,value in paths:
        r=q
        for key in path[:-1]:r=r[key]
        if value is REMOVE:del r[path[-1]]
        else:r[path[-1]]=value
    return q
REMOVE=object()
checks={
 "wrong-target-arch":mut((("target_arch",),"x86_64")),
 "wrong-target-os":mut((("target_os",),"linux")),
 "wrong-upstream":mut((("upstream",),"aa"*20)),
 "wrong-blob":mut((("b_blob",),"aa"*20)),
 "bad-schema-type":mut((("schema_version",),True)),
 "unsupported-profile":mut((("profile",),"turbo")),
 "bad-clock":mut((("clock",),"wall_ns")),
 "wrong-oracle-cases":mut((("oracle_cases",),7681)),
 "bad-oracle-bool":mut((("results",0,"oracle_ok"),1)),
 "bad-first-digest":mut((("results",0,"output_digest_hex"),"00"*8)),
 "bad-last-digest":mut((("results",-1,"output_digest_hex"),"00"*8)),
 "bad-id":mut((("results",0,"id"),"invalid")),
 "duplicate-id":mut((("results",0,"id"),valid["results"][1]["id"])),
 "duplicate-item":mut((("results",0),valid["results"][1])),
 "missing-item":mut((("results",0),REMOVE)),
 "wrong-fills":mut((("results",0,"section_fills"),191)),
 "wrong-fills-type":mut((("results",0,"section_fills"),192.0)),
 "bad-cells":mut((("results",0,"padded_cells"),7999)),
 "missing-sample":mut((("results",-1,"samples",0),REMOVE)),
 "wrong-order":mut((("results",-1,"samples",0,"order"),"BA")),
 "bad-time-float":mut((("results",0,"samples",0,"a_ns"),1.0)),
 "bad-time-bool":mut((("results",0,"samples",0,"a_ns"),True)),
 "bad-time-zero":mut((("results",0,"samples",0,"a_ns"),0)),
 "bad-time-negative":mut((("results",0,"samples",0,"a_ns"),-1)),
 "nonfinite-time":mut((("results",0,"samples",0,"a_ns"),float("nan"))),
 "missing-time":mut((("results",0,"samples",0,"a_ns"),REMOVE)),
 "zero-elapsed":mut((("elapsed_wall_ms",),0)),
 "top-level-not-object":[],
 "invalid-results-type":mut((("results",),{})),
 "overflow-u64-ns":mut((("results",0,"samples",0,"a_ns"),1<<64)),
 "overflow-u64-wall":mut((("elapsed_wall_ms",),1<<64)),
 "null-result-object":mut((("results",0),None)),
 "list-sample-object":mut((("results",0,"samples",0),[])),
 "bad-id-type":mut((("results",0,"id"),[])),
 "invalid-utf8-schema-value":mut((("status",),"\ud800")),

}
extra_cases={
 "extra-field":mut((("unexpected",),"extra")),
 "extra-sample-field":mut((("results",0,"samples",0,"extra"),True)),
 "nonstandard-nan-in-unused-field":mut((("unused",),float("nan"))),
 "nonstandard-infinity-in-unused-field":mut((("unused",),float("inf"))),

 "physically-impossible-cpu-vs-wall":mut((("elapsed_wall_ms",),1), (("results",0,"samples",0,"a_ns"),10**16)),
}
def dump(x):return json.dumps(x,separators=(",",":"),allow_nan=True)
def run(t,raw,host=False,opt=False):
    t.write_text(raw)
    cmd=[sys.executable,*(['-O']if opt else []),str(a.validator.resolve()),str(t),*(['--host']if host else [])]
    return subprocess.run(cmd,capture_output=True,text=True)
with tempfile.TemporaryDirectory() as d:
 t=pathlib.Path(d)/"synthetic.json"
 q=run(t,dump(base),host=True);assert q.returncode==0
 q=run(t,dump(base));assert q.returncode!=0
 q=run(t,dump(valid));assert q.returncode==0
 full=copy.deepcopy(valid);full["profile"]="full";full["elapsed_wall_ms"]*=10
 for item in full["results"]:item["section_fills"]=1024;item["samples"]*=2
 q=run(t,dump(full));assert q.returncode==0
 print("Positive host + synthetic quick/full structural fixtures pass; host rejected in Android mode.")
 negative={k:dump(v)for k,v in checks.items() if a.hardened or k not in {"overflow-u64-wall","overflow-u64-ns"}}
 text=dump(valid)
 negative["duplicate-top-key"]='{"schema_version":1,'+text[1:]
 negative["duplicate-nested-key"]=text.replace('"a_ns":','"a_ns":1,"a_ns":',1)
 negative["oversized-file"]=text+" "*65537
 negative["truncated-json"]=text[:-3]
 negative["trailing-json"]=text+"{}"
 soft=[]
 for name,raw in negative.items():
   r=run(t,raw)
   assert r.returncode!=0,"invalid accepted: "+name
   if r.stdout:soft.append(name)
 print(f"{len(negative)} crafted invalid reports rejected; {len(soft)} wrote partial CSV before rejection: {', '.join(soft)}")
 if a.hardened:assert not soft
 for name,r in extra_cases.items():
   res=run(t,dump(r));print(f"strictness gap {name}: {'ACCEPTED'if res.returncode==0 else 'rejected'}")
   if a.hardened:assert res.returncode!=0 and not res.stdout
 opt=run(t,dump(checks["wrong-upstream"]),opt=True)
 print("optimized-python wrong pinned upstream:", "ACCEPTED"if opt.returncode==0 else "rejected")
 if a.hardened:assert opt.returncode!=0 and not opt.stdout
 opt=run(t,dump(checks["bad-first-digest"]),opt=True)
 print("optimized-python bad digest:", "ACCEPTED"if opt.returncode==0 else "rejected")
 if a.hardened:
   assert opt.returncode!=0 and not opt.stdout
   assert run(t,dump(valid),opt=True).returncode==0
   print("Hardened checks remain active under optimized Python.")
 print("The Android-looking reports above were manually fabricated for validator tests; never classify as an actual phone benchmark.")
