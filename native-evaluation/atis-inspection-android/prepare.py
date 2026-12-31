#!/usr/bin/env python3
"""Exact .27 original-ID source-only ATIS inspector candidate."""
from pathlib import Path
import hashlib,json,shutil,sys
r=Path(__file__).resolve().parent;ne=r.parent;repo=ne.parent
if len(sys.argv)!=3:raise SystemExit("prepare.py <exact .27 version Android> <empty outside scratch>")
base,out=map(lambda p:Path(p).resolve(),sys.argv[1:])
if any(out.is_relative_to(p) or p.is_relative_to(out) for p in (repo,base)):raise SystemExit("separate outside scratch only")
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def pin(p,h):
 if not p.is_file() or p.is_symlink() or sha(p)!=h:raise SystemExit("pin mismatch "+str(p))
def entries(p):return {n:h for h,n in (line.split("  ",1) for line in p.read_text().splitlines())}
def gate(folder,manifest,h):
 pin(folder/"results/SHA256SUMS",manifest)
 for n,v in entries(folder/"results/SHA256SUMS").items():pin(folder/n,v)
 pin(folder/"results/gate.json",h)
 return json.loads((folder/"results/gate.json").read_text())
review=ne/"release-025-class-allowlist"
pin(review/"SHA256SUMS","0aa7c9354c6787d5ff65a822d9ea7adc986d5d04ab75a6fffbc09480ab801fdc")
pin(review/"reviewed-sources.sha256","2d09a9f81e8bee731d1be4f7478875ff62a5471d1ae2315853dbe4ca2c716308")
g=gate(ne/"multi-y-finite-interactive-android","ae3c6edb36c889e60704bd06b208c6f978d9491da7fcd8736ea1dad4ef1d96c0","95060e65d1e6b36bb55754d2067c1a44847f79a62feeda80c5ebf7273be200fd")
v=gate(ne/"voxel-opt/release-026-version-preparation","caf240064638ab31b84030f36c15060a7efd799d020a6a2f25f7723cba7704a2","4dd125fb0db44b4106b6d8b382d8a6f74447b3de3c9e08b55fcbf454ad4719af")
d=gate(ne/"multi-y-finite-continuous-diagnostics-android","8f7cff1f9fdc73f9d96401e7eedd8cca113df1aa3773609db0f432dc5d68fd7e","7d99a9c89b53e733cb9f9f409ef9c53d277dc4623211158c08eabbe1288219e0")
n=gate(ne/"voxel-opt/release-027-version-preparation","24f7d31114b0d77a39c203a4b0afa9743f501792c752c42e06e7141b471dc413","bae8f5fa668d415c8a969f57512fe4a95a4bac9aa8be2f172995f0c051e7e5cd")
expected={"src/"+p:h for p,h in entries(review/"reviewed-sources.sha256").items()}
expected.update(g["added"]);expected.update({p:x["new"]for p,x in g["changed"].items()});expected.update({p:x["new"]for p,x in v["android_replaced"].items()})
expected.update(d["added"]);expected.update({p:x["new"]for p,x in d["changed"].items()});expected.update({p:x["new"]for p,x in n["android_replaced"].items()})
actual={str(f.relative_to(base)):f for f in (base/"src").rglob("*.java")if f.is_file()}
actual["AndroidManifest.xml"]=base/"AndroidManifest.xml"
if len(expected)!=90 or set(actual)!=set(expected):raise SystemExit("exact .27 89 Java + relative manifest required")
for p,h in expected.items():pin(actual[p],h)
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch only")
a=out/"android";shutil.copytree(base,a)
p=Path("src/io/opencore/voxelpreview")
adds=["AtisInspection.java","AtisInspectionGate.java","AtisInspectionActivity.java"];changed=["LauncherActivity.java","VoxelApplication.java"]
for name in adds+changed:shutil.copyfile(r/p/name,a/p/name)
m=a/"AndroidManifest.xml";s=m.read_text();assert s.count("    </application>")==1
m.write_text(s.replace("    </application>",'        <activity android:name=".AtisInspectionActivity" android:exported="false"/>\n    </application>'))
def files(d):return {str(f.relative_to(d)):sha(f)for f in d.rglob("*")if f.is_file()}
x,y=files(base),files(a);add={str(p/z)for z in adds};replace={str(p/z)for z in changed}|{"AndroidManifest.xml"}
assert set(y)-set(x)==add and not set(x)-set(y) and {z for z in x if x[z]!=y[z]}==replace
(out/"gate.json").write_text(json.dumps({"scope":"atis_manual_read_only_source_only_027","prior_gate":sha(ne/"voxel-opt/release-027-version-preparation/results/gate.json"),"added":{z:y[z]for z in sorted(add)},"changed":{z:{"old":x[z],"new":y[z]}for z in sorted(replace)}},sort_keys=True,indent=2)+"\n")
print("PASS exact .27 source stage: three added Java, two narrow integration replacements, one internal manifest Activity; version unchanged")
