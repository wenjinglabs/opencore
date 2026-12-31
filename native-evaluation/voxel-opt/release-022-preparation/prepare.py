#!/usr/bin/env python3
"""Exact prospective 0.22 local prep, fresh scratch outside repository ONLY."""
from pathlib import Path
import hashlib,shutil,subprocess,sys
here=Path(__file__).resolve().parent;repo=here.parents[2]
out=Path(sys.argv[1]).resolve()
if out==repo or repo in out.parents or out in repo.parents:raise SystemExit("fresh scratch outside repository required")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch target required")
for row in (here/'source-pins.sha256').read_text().splitlines():
 expected,path=row.split('  ',1)
 if hashlib.sha256((repo/path).read_bytes()).hexdigest()!=expected:raise SystemExit("source pin mismatch: "+path)
r=repo/'native-evaluation';new=out/'native-evaluation';v=new/'voxel-opt';v.mkdir(parents=True)
for name in ('android','manual-feedback-android','streaming-benchmark-android','streaming-editable-ui-android','streaming-preview-android','sustained-feedback-prototype','triage'):
 shutil.copytree(r/'voxel-opt'/name,v/name,ignore=shutil.ignore_patterns('__pycache__'))
for name in ('native-preview-feedback-client','streaming-editable-android','native-preview-report-transport'):
 shutil.copytree(r/name,new/name,ignore=shutil.ignore_patterns('__pycache__'))
owned=new/'original-scene-owned-perf-report/results';owned.mkdir(parents=True)
shutil.copyfile(r/'original-scene-owned-perf-report/results/results.jsonl',owned/'results.jsonl') # exact synthetic held-back kind fixture, remains Worker denied
worker=new/'native-preview-telemetry';(worker/'test').mkdir(parents=True)
shutil.copytree(r/'native-preview-telemetry/src',worker/'src')
shutil.copytree(r/'native-preview-telemetry/migrations',worker/'migrations')
for n in ('Replay018Fixtures.java','Replay019Fixtures.java','Replay020Fixtures.java','Snapshot020Fixtures.java','Replay021Fixtures.java','Snapshot021Fixtures.java'):
 p=r/'native-preview-telemetry/test'/n
 if p.exists():shutil.copyfile(p,worker/'test'/n)
subprocess.run(['patch','--batch','--forward','--fuzz=0','-p1','-i',str(here/'release.patch')],cwd=out,check=True)
for rel in ('src/schema.mjs','migrations/0001_native_preview.sql'):assert (worker/rel).read_bytes()==(r/'native-preview-telemetry'/rel).read_bytes()
source=v/'android/src/io/opencore/voxelpreview'
assert (source/'ManualFeedback.java').read_bytes()==(v/'manual-feedback-android/src/io/opencore/voxelpreview/ManualFeedback.java').read_bytes()==(new/'native-preview-feedback-client/ManualFeedback.java').read_bytes()
assert (source/'FeedbackPanel.java').read_bytes()==(v/'manual-feedback-android/src/io/opencore/voxelpreview/FeedbackPanel.java').read_bytes()
print("Staged exact 0.22 prospective local prep only; prior signed0.21 untouched, no Worker admission, new Activity or owner route.")
