#!/usr/bin/env python3
"""Isolate exact 0.23 Android source + reviewed ticker, do not modify production."""
from pathlib import Path
import hashlib,json,shutil,subprocess,sys
r=Path(__file__).resolve().parent; repo=r.parent.parent
if len(sys.argv)!=3:raise SystemExit("prepare.py <base android tree> <empty scratch dir outside repo>")
base=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();p=Path("src/io/opencore/voxelpreview")
if out.is_relative_to(repo):raise SystemExit("scratch outside repo")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch only")
a=p/"EditableScene3DManualActivity.java";m=p/"EditableScene3DManualSession.java";t=p/"EditableScene3DInteractiveTicker.java";touch=p/"Scene3DTouchInput.java"
def digest(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def pin(path,sha):
 if digest(path)!=sha:raise SystemExit("source pin mismatch "+str(path))
pin(base/a,"22f4c59516c5b837f7491c88006a5704b62d9d164d9f243f7a94a341a3bc2c63")
pin(base/m,"a3065abbfad94aa80f1694ed6b94a48ceea4d5e5b9f2a5b5ba2d9c1ffad2058e")
pin(base/touch,"4c9f61f1c449bc04f0299931a542d20f9b866606398df18d15160751d344f446")
driver=r.parent/"multi-y-editable-interactive"
pin(driver/"prepare.py","902dfbd77a9bcf997fec8bdf95b89eea3f38c88dc02dd3ebaafd9e04e5ea75e1")
pin(driver/t.name,"ea0983b0a64be32701d3d7cd43aeeab721df2a214792ced8e02123289dfa5896")
subprocess.run([sys.executable,str(driver/"prepare.py"),str(out/"generated")],check=True)
pin(out/"generated"/m.name,"04eb005d0a11f7bf29c29da50647e536551dc1036a6cba1ac1cf1a3a0f6a01c6")
# Require the actual candidate baseline owner/schema/holder dependencies,
# not only the independent generated proof. Unknown rebase must re-audit.
for name,sha in {
    "EditableScene3DInfo.java":"71282587e9a6e7acd4ac34a5ddd29338dce5b10873aea1d054a4f767ea28334a",
    "EditableScene3DRoute.java":"542dbeaba39faec81c7734b205e03fa07c42a14f718780f1efd15e327dd93a53",
    "EglOwnerLoop.java":"9e4255d858237e8ea151c0060271a7e3b168004625c9e0c4730578d65610a743",
    "EditableScene3DEntryHandoff.java":"fafdd7c62d2009489b1fbe1fd49debe708cfc9cb3c78f20d0095dd583caef14c",
    "StreamingEntryGate.java":"2152583019ceb4fdef29842ae6f6d6550d3866df64eb7281ca77ed0803643cc0",
    "EditableScene3DExecution.java":"eaa3e7236f1cab855de1ce9763044234fdaaa26091b406d1ca03ed17bb88c076",
    "EditableScene3DCpuPort.java":"e987e25e6555e02ad9d3ffd94e6b0cf907cb3a8a2c77174e1d0de4e7876eedbf",
    "EditableScene3DOwnerPort.java":"842c06289801e4004ccd99d87c2a572026285ae239d2ba5f0bac87c3611542d9",
    "EditableScene3DJniCalls.java":"925effbde2c09e063ce0bbbee165b382e7cd67c2c4b31ea33c2c552a763f160e",
    "AndroidEgl14Backend.java":"cbb9cea7e0fd3b91d847d842bcfc5c5640008382a44f6e87f45643d674fc0a79",
    "AndroidDisplayRef.java":"2df7f92480d53beb4ddcfd3683246543f7a2f7b5bafeb4982c26b77a19ea46b4",
    "SurfaceHolderEglBridge.java":"347eeb8e5f1c268e1a917b40978300b6552cd7ab31014c9f2b83e8c3e1d99102",
    "EditableScene3DPreview.java":"14622d09371a4daacb8f7f9bc9d8493a8d16ef266c28904befefc3e7a6251e22",
    "EditableScene3DForm.java":"924d1b17c6704ad4b28a0fd5178e62266c475e707f0cad5acf9cca7c14ca4fc7",
    "EditableScene3DManualIntent.java":"9ce0e038e17680ecba223e88c21fcc3d9eedc6f54915256ac615039abeb0c903",
}.items():pin(base/p/name,sha)
# Only existing approved class and one addition. Manifest/base version/other
# scene routes (including read-only) remain byte-identical.
android=out/"android";shutil.copytree(base,android)
if (android/t).exists():raise SystemExit("unexpected existing ticker")
shutil.copyfile(out/"generated"/m.name,android/m)
shutil.copyfile(driver/t.name,android/t)
subprocess.run(["patch","--batch","--forward","--fuzz=0","-p0","-i",str(r/"activity-interactive.patch")],cwd=android/p,check=True)
def files(d):return {str(f.relative_to(d)):digest(f) for f in d.rglob("*") if f.is_file()}
before,after=files(base),files(android)
changed={k for k in before if k in after and before[k]!=after[k]}
if changed!={str(a),str(m)} or set(after)-set(before)!={str(t)} or set(before)-set(after):raise SystemExit("unexpected source delta")
record={"schema":1,"scope":"source_only_no_version_manifest_native_change","replaced":{k:after[k] for k in sorted(changed)},"added":{str(t):after[str(t)]},"base_manifest_sha256":before["AndroidManifest.xml"]}
(out/"gate.json").write_text(json.dumps(record,sort_keys=True,indent=2)+"\n")
print("PASS exact isolated source delta two Java replacements + one ticker; all other sources and manifest unchanged")
