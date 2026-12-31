#!/usr/bin/env python3
"""Isolated source candidate: existing read-only Activity + local metric flow."""
from pathlib import Path
import hashlib,json,shutil,subprocess,sys
r=Path(__file__).resolve().parent;repo=r.parent.parent
if len(sys.argv)!=3:raise SystemExit("prepare.py <base android tree> <empty scratch outside repo>")
base=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();p=Path("src/io/opencore/voxelpreview")
if out.is_relative_to(repo):raise SystemExit("scratch outside repo")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch only")
def digest(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def pin(path,sha):
 if digest(path)!=sha:raise SystemExit("source pin mismatch "+str(path))
for name,sha in {
 "OriginalScene3DManualActivity.java":"68b2388283bc604f7977d6473f465b671c5d1b6997b3ead75c6f2c294cc208a5",
 "Scene3DManualSession.java":"37dd0a89494dc9d5e5602f5a37fdc2118ac9b38174ed39d9eb623eb0f39bf192",
 "Scene3DPresentInfo.java":"571969b18582d45e480612f9fdcf9cc20b6fcfeeda877636b6559caf1b9483ec",
 "Scene3DInteractive.java":"87e8f066b0f2832732593915e724dc18fc84223fc0b1a0055a43fc60da199522",
 "Scene3DInteractiveTicker.java":"190fbd9d68d011409c0721673a2c6c2eac44a0193269f60eddecc23cadb31d54",
 "Scene3DTouchInput.java":"4c9f61f1c449bc04f0299931a542d20f9b866606398df18d15160751d344f446",
 "EglOwnerLoop.java":"9e4255d858237e8ea151c0060271a7e3b168004625c9e0c4730578d65610a743",
 "SurfaceHolderEglBridge.java":"347eeb8e5f1c268e1a917b40978300b6552cd7ab31014c9f2b83e8c3e1d99102",
 "Scene3DInfo.java":"0d087786f49b4b4deccf42c77bad45fd0ca3e0164c04e8ce2ce5f6f64fa78eb1",
 "Scene3DRoute.java":"1b8475288572de6aae53b2639870912dca1e72dccda5f84010d8190c9ea5138f",
 "Scene3DEntryHandoff.java":"8015db2ad7444403b4d741e8ab3052059d3f260731c3b79773a2337794c66970",
 "Scene3DPresentJniAdapter.java":"40fcf2515c854828ddbf30a758c44872e800bffc3182b25764143dfe6c6e647a",
 "OriginalScene3DPreview.java":"8f131139eeef4b9b93bfe4c30a9351857ee0b37f7ba086c4b06c9206e39eee99",
 "StreamingEntryGate.java":"2152583019ceb4fdef29842ae6f6d6550d3866df64eb7281ca77ed0803643cc0",
 "StreamingPreviewLaunch.java":"0b206b63fdabb55b559bf46ee751a47054bfdb091bd87467cf16c2881e9969ec",
 "AndroidEgl14Backend.java":"cbb9cea7e0fd3b91d847d842bcfc5c5640008382a44f6e87f45643d674fc0a79",
 "AndroidDisplayRef.java":"2df7f92480d53beb4ddcfd3683246543f7a2f7b5bafeb4982c26b77a19ea46b4"
}.items():pin(base/p/name,sha)
probe=r.parent/"phone-process-boundary-probe"
for name,sha in {
 "PhoneProcessBoundary.java":"f65bcead742e6ba0944e06335cf7c2b2442c1532b111bad62c7ef7b47174182e",
 "AndroidPhoneProcessReader.java":"07b29f9637acb9df962543e561132f4b6d10369c08bae6feade95fa3f0f5b33a"
}.items():pin(probe/name,sha)
android=out/"android";shutil.copytree(base,android)
added={}
for folder,names in ((probe,("PhoneProcessBoundary.java","AndroidPhoneProcessReader.java")),(r/p,("PhoneProcessBoundaryFlow.java","PhoneProcessSampleWorker.java"))):
 for name in names:
  dest=android/p/name
  if dest.exists():raise SystemExit("unexpected already integrated "+name)
  shutil.copyfile(folder/name,dest);added[str(p/name)]=digest(dest)
a=p/"OriginalScene3DManualActivity.java"
subprocess.run(["patch","--batch","--forward","--fuzz=0","-p0","-i",str(r/"activity-process-metrics.patch")],cwd=android/p,check=True)
def files(d):return {str(f.relative_to(d)):digest(f) for f in d.rglob("*") if f.is_file()}
x,y=files(base),files(android)
if set(y)-set(x)!=set(added) or set(x)-set(y) or {k for k in x if x[k]!=y[k]}!={str(a)}:raise SystemExit("unexpected source delta")
(out/"gate.json").write_text(json.dumps({"schema":1,"scope":"local_phone_process_boundaries_source_only","replaced":{str(a):y[str(a)]},"added":added,"base_manifest_sha256":x["AndroidManifest.xml"]},sort_keys=True,indent=2)+"\n")
print("PASS exact isolated read-only Activity replacement + four additions; other source/manifest/old editable unchanged")
