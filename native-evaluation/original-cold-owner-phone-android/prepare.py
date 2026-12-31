#!/usr/bin/env python3
"""Pin exact .24 baseline, generate staged Android only; no DSO/build/sign."""
from pathlib import Path
import hashlib,json,shutil,subprocess,sys
r=Path(__file__).resolve().parent;repo=r.parent.parent
if len(sys.argv)!=3:raise SystemExit("prepare.py <exact .24 android source> <empty scratch outside repo>")
base=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();p=Path("src/io/opencore/voxelpreview");benchp=Path("src/io/opencore/coldownerbench")
if out.is_relative_to(repo) or out.is_relative_to(base) or base.is_relative_to(out):raise SystemExit("scratch outside repo/base only")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch only")
def digest(f):return hashlib.sha256(f.read_bytes()).hexdigest()
def pin(f,sha):
 if digest(f)!=sha:raise SystemExit("source pin mismatch "+str(f))
pins={
 "LauncherActivity.java":"12d1c4337927f37844b7784252691898bee7069222442f0a61ad7542b8cac6b8",
 "MainActivity.java":"a179e46877b91c4019ddad25002f036c60a891229cfb205671c30c5ba54ccaea",
 "TypedSectionViewerActivity.java":"0f7371604059c56ca64d2479dd536ae40a8d9c365c858a61a637ab252b2b20b7",
 "StreamingEntryGate.java":"2152583019ceb4fdef29842ae6f6d6550d3866df64eb7281ca77ed0803643cc0",
 "TypedPreviewHandoff.java":"abb9b60909d8e150e2c6f8e76f139ee1d5ef05b186b2517837caeecf167e1edc",
 "WorldSlotGate.java":"05f7587b830ab3498e0894b8754380aebb1f2c786ab3b804b22e63e09c6ed7a3",
 "StreamingPreviewLaunch.java":"0b206b63fdabb55b559bf46ee751a47054bfdb091bd87467cf16c2881e9969ec",
 "VoxelApplication.java":"ff64fd3bda81f004f915191cca7ca8ac91fcc3d09910b9aa6d9a7ed8c9ae4830",
 "BenchmarkPlanDocuments.java":"69864e5bd04b4605024bc78b91896afc014752d7fd0d7cb4a1b70a0660beea27"}
for n,h in pins.items():pin(base/p/n,h)
# Authenticate every reviewed .24 Java source and exact Java file set,
# including classes outside the immediate diff; no hidden new native
# entry point or unrelated unreviewed source during composition.
reviewed=r.parent/"release-024-class-allowlist/reviewed-sources.sha256"
pin(reviewed,"58aedcd2ff874e17eeb883a766ab1b6d57a6e31dd1bf2249572552625ad73bb7")
entries={}
for line in reviewed.read_text().splitlines():
 h,n=line.split("  ",1)
 if n in entries or not n.endswith(".java"):raise SystemExit("invalid reviewed Java manifest")
 entries[n]=h
java_root=base/"src";actual={str(f.relative_to(java_root)):f for f in java_root.rglob("*.java") if f.is_file()}
if len(entries)!=74 or set(entries)!=set(actual):raise SystemExit("unreviewed Java source set")
for n,h in entries.items():
 if actual[n].is_symlink():raise SystemExit("unexpected Java symlink")
 pin(actual[n],h)
pin(base/"AndroidManifest.xml","6114c0c7247b639a8426bd9bad7163aca010b5ef66519fc0e69c38bc2c66af12")
bench=r.parent/"original-cold-owner-phone-ab"
for n,h in {"NativeColdOwner.java":"81ed813e56e256c0b916e3d7b8ca03d2b20d928648446051a6138ae1899a5a9c","AndroidColdOwner.java":"f583487f2de5f2909c12a0833727ae31470613dd2bd98622ee2ca207750e36fe","results/reference.json":"0f3b7aec9c6a6c9beef1a7111dbcddc6c5d6bed9af61e067f01812d3733281ee"}.items():pin(bench/n,h)
patches=out/"patches";subprocess.run([sys.executable,str(r/"make-patches.py"),str(base),str(patches)],check=True)
android=out/"android";shutil.copytree(base,android);added={}
for n in ("ColdOwnerIsolation.java","ColdOwnerBenchmarkFlow.java","ColdOwnerReportCheck.java","ColdOwnerBenchmarkWorker.java","ColdOwnerBenchmarkActivity.java"):
 dest=android/p/n;assert not dest.exists();shutil.copyfile(r/p/n,dest);added[str(p/n)]=digest(dest)
assert not (android/benchp).exists();(android/benchp).mkdir(parents=True)
for n in ("NativeColdOwner.java","AndroidColdOwner.java"):
 dest=android/benchp/n;shutil.copyfile(bench/n,dest);added[str(benchp/n)]=digest(dest)
changed=set()
for n in ("LauncherActivity.java","MainActivity.java","TypedSectionViewerActivity.java","StreamingEntryGate.java","TypedPreviewHandoff.java","VoxelApplication.java","BenchmarkPlanDocuments.java"):
 subprocess.run(["patch","--batch","--forward","--fuzz=0","-p0","-i",str(patches/(n+".patch"))],cwd=android/p,check=True);changed.add(str(p/n))
subprocess.run(["patch","--batch","--forward","--fuzz=0","-p0","-i",str(patches/"AndroidManifest.xml.patch")],cwd=android,check=True);changed.add("AndroidManifest.xml")
def files(d):return {str(f.relative_to(d)):digest(f)for f in d.rglob("*")if f.is_file()}
x,y=files(base),files(android)
assert set(y)-set(x)==set(added) and not set(x)-set(y) and {k for k in x if x[k]!=y[k]}==changed
(out/"gate.json").write_text(json.dumps({"schema":1,"scope":"restored_cold_owner_exclusive_source_candidate","added":added,"replaced":{k:y[k]for k in sorted(changed)},"baseline_manifest_sha256":x["AndroidManifest.xml"]},indent=2,sort_keys=True)+"\n")
print("PASS exact source delta 7 Java additions, 7 replacements, one internal manifest insertion; version24 unchanged, no native/DSO/package")
