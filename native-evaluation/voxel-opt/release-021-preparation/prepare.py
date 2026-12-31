#!/usr/bin/env python3
"""Generate exact 0.21 release-prep candidate in FRESH scratch only.
Never apply this script to actual repository; root owns production transition.
"""
from pathlib import Path
import hashlib,shutil,subprocess,sys
here=Path(__file__).resolve().parent
repo=here.parents[2]
out=Path(sys.argv[1]).resolve()
if out==repo or repo in out.parents or out in repo.parents:raise SystemExit("fresh scratch outside repository required")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch target required")
for row in (here/'source-pins.sha256').read_text().splitlines():
 expected,path=row.split('  ',1)
 if hashlib.sha256((repo/path).read_bytes()).hexdigest()!=expected:raise SystemExit("source pin mismatch: "+path)
r=repo/'native-evaluation';new=out/'native-evaluation';v=new/'voxel-opt'
v.mkdir(parents=True)
for name in ('android','manual-feedback-android','streaming-benchmark-android','streaming-editable-ui-android','streaming-preview-android','sustained-feedback-prototype','triage'):
 shutil.copytree(r/'voxel-opt'/name,v/name,ignore=shutil.ignore_patterns('__pycache__'))
for name in ('native-preview-feedback-client','streaming-editable-android','native-preview-report-transport'):
 shutil.copytree(r/name,new/name,ignore=shutil.ignore_patterns('__pycache__'))
worker=new/'native-preview-telemetry';(worker/'test').mkdir(parents=True)
shutil.copytree(r/'native-preview-telemetry/src',worker/'src')
shutil.copytree(r/'native-preview-telemetry/migrations',worker/'migrations')
for n in ('Replay018Fixtures.java','Replay019Fixtures.java','Replay020Fixtures.java','Snapshot020Fixtures.java'):
 shutil.copyfile(r/'native-preview-telemetry/test'/n,worker/'test'/n)
subprocess.run(['patch','--batch','--forward','--fuzz=0','-p1','-i',str(here/'release.patch')],cwd=out,check=True)
assert (worker/'src/schema.mjs').read_bytes()==(r/'native-preview-telemetry/src/schema.mjs').read_bytes()
print("Staged 0.21 local release-prep only; no new Activity source, no signed APK or Worker admission.")
