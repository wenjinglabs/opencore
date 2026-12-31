#!/usr/bin/env python3
"""Optional local diagnostics source stage: exact original-ID .26, not packaging."""
from pathlib import Path
import hashlib,json,sys,shutil
r=Path(__file__).resolve().parent;ne=r.parent;repo=ne.parent
if len(sys.argv)!=3:raise SystemExit("prepare.py <reviewed original-ID .26 android> <empty outside scratch>")
base,out=map(lambda p:Path(p).resolve(),sys.argv[1:])
if any(out.is_relative_to(p) or p.is_relative_to(out) for p in (repo,base)):raise SystemExit("separate outside scratch only")
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def pin(p,h):
 if not p.is_file() or p.is_symlink() or sha(p)!=h:raise SystemExit("pin mismatch "+str(p))
def entries(p):return {n:h for h,n in (line.split("  ",1) for line in p.read_text().splitlines())}
review=ne/"release-025-class-allowlist"
pin(review/"SHA256SUMS","0aa7c9354c6787d5ff65a822d9ea7adc986d5d04ab75a6fffbc09480ab801fdc")
pin(review/"reviewed-sources.sha256","2d09a9f81e8bee731d1be4f7478875ff62a5471d1ae2315853dbe4ca2c716308")
cont=ne/"multi-y-finite-interactive-android/results"
pin(cont/"SHA256SUMS","ae3c6edb36c889e60704bd06b208c6f978d9491da7fcd8736ea1dad4ef1d96c0")
pin(cont/"gate.json","95060e65d1e6b36bb55754d2067c1a44847f79a62feeda80c5ebf7273be200fd")
prev=ne/"voxel-opt/release-026-version-preparation/results"
pin(prev/"SHA256SUMS","caf240064638ab31b84030f36c15060a7efd799d020a6a2f25f7723cba7704a2")
pin(prev/"gate.json","4dd125fb0db44b4106b6d8b382d8a6f74447b3de3c9e08b55fcbf454ad4719af")
g=json.loads((cont/"gate.json").read_text());v=json.loads((prev/"gate.json").read_text())
expected={"src/"+n:h for n,h in entries(review/"reviewed-sources.sha256").items()}
expected.update(g["added"]);expected.update({n:x["new"] for n,x in g["changed"].items()})
expected.update({n:x["new"] for n,x in v["android_replaced"].items()})
actual={str(f.relative_to(base)):f for f in (base/"src").rglob("*.java") if f.is_file()}
actual["AndroidManifest.xml"]=base/"AndroidManifest.xml"
if len(expected)!=89 or set(actual)!=set(expected):raise SystemExit("exact 88 Java + relative .26 manifest required")
for n,h in expected.items():pin(actual[n],h)
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty outside scratch only")
a=out/"android";shutil.copytree(base,a)
p=Path("src/io/opencore/voxelpreview")
names=("FiniteScene3DManualActivity.java","FiniteScene3DInteractiveTicker.java","FiniteContinuousMetrics.java")
for n in names:shutil.copyfile(r/p/n,a/p/n)
def files(d):return {str(f.relative_to(d)):sha(f) for f in d.rglob("*") if f.is_file()}
x,y=files(base),files(a)
added={str(p/names[2])};changed={str(p/n) for n in names[:2]}
assert set(y)-set(x)==added and not set(x)-set(y) and {n for n in x if x[n]!=y[n]}==changed
(out/"gate.json").write_text(json.dumps({"scope":"optional_local_finite_continuous_metrics_026_source_only","base_gate":sha(prev/"gate.json"),"manifest":y["AndroidManifest.xml"],"added":{n:y[n]for n in added},"changed":{n:{"old":x[n],"new":y[n]}for n in sorted(changed)}},indent=2,sort_keys=True)+"\n")
print("PASS exact 88 Java + .26 manifest; optional stage 89 Java, two changed + one new local diagnostics only")
