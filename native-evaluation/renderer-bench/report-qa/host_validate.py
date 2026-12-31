#!/usr/bin/env python3
"""Validate actual Linux host CLI for both suites/profiles (no phone claims)."""
import json,pathlib,subprocess,sys,time
import validate_report as v
exe=pathlib.Path(sys.argv[1]).resolve();out=pathlib.Path(sys.argv[2]);out.mkdir(exist_ok=True,parents=True)
for suite,profile in [(0,0),(1,0),(0,1),(1,1)]:
 st=time.monotonic_ns();p=subprocess.run([exe,str(suite),str(profile)],capture_output=True,timeout=300);wall=(time.monotonic_ns()-st)//1_000_000
 if p.returncode or not p.stdout:raise RuntimeError(("native host CLI failed",suite,profile,p.returncode,p.stderr[:400]))
 b=json.loads(p.stdout,object_pairs_hook=v.pad.object_pairs,parse_constant=v.pad.invalid_constant)
 label=["padding","sides"][suite];mode=["quick","full"][profile]
 env={"report_schema_version":1,"app_version":"0.1.0","suite":label,"profile":mode,"report_valid":True,"interrupted_foreground":False,
      "device":{"manufacturer":"Synthetic host envelope","model":"Not a handset","abis":["x86_64"],"android_release":"host-fixture","api_level":35},
      "thermal_status_start":None,"thermal_status_end":None,"benchmark":b,"elapsed_wall_ms":wall}
 report=v.validate(env,host=True)
 try:v.validate(env)
 except ValueError:pass
 else:raise RuntimeError("host report accepted by default")
 # Save host-native outputs directly, not a fake mobile report.
 (out/f"{label}-{mode}-host-native.json").write_text(json.dumps(b,indent=2)+"\n")
 print("PASS actual Linux host",label,mode,report["case_count"],report["raw_groups"],"wall_ms",wall,flush=True)
for args in [[],["0"],["2","0"],["0","2"],["-1","0"],["1","-1"],["x","0"]]:
 p=subprocess.run([exe,*args],capture_output=True,timeout=15)
 if not p.returncode:raise RuntimeError(("invalid CLI accepted",args))
 # If native reports an error JSON, it must not contain timed partial samples.
 if p.stdout:
  b=json.loads(p.stdout);v.need(b.get("status")=="error" and all(k not in b for k in ("results","samples","csv")),"invalid CLI returned partial timings")
print("PASS seven invalid native CLI argument vectors; no partial timings")
