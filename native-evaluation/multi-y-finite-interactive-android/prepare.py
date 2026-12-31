#!/usr/bin/env python3
"""Exact reviewed original-ID .25 source-only finite interactive candidate, version unchanged."""
from pathlib import Path
import hashlib,sys,shutil,subprocess,json
r=Path(__file__).resolve().parent;ne=r.parent;repo=ne.parent
if len(sys.argv)!=3:raise SystemExit("prepare.py <exact reviewed .25 Android> <empty outside scratch>")
base=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve()
if out.is_relative_to(repo) or out.is_relative_to(base) or base.is_relative_to(out):raise SystemExit("outside scratch only")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch only")
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def pin(p,h):
 if not p.is_file() or p.is_symlink() or sha(p)!=h:raise SystemExit("source mismatch "+str(p))
review=ne/"release-025-class-allowlist";pin(review/"SHA256SUMS","0aa7c9354c6787d5ff65a822d9ea7adc986d5d04ab75a6fffbc09480ab801fdc")
pin(review/"reviewed-sources.sha256","2d09a9f81e8bee731d1be4f7478875ff62a5471d1ae2315853dbe4ca2c716308")
pin(base/"AndroidManifest.xml","9934ea07bcecb91ea5c7fc206cae3420dd2f243563079e95f75dcd1c53271701")
expected=dict((n,h)for h,n in (line.split("  ",1)for line in (review/"reviewed-sources.sha256").read_text().splitlines()))
actual={str(f.relative_to(base/"src")):f for f in (base/"src").rglob("*.java") if f.is_file()}
if len(expected)!=87 or set(actual)!=set(expected):raise SystemExit("exact87 reviewed .25 Java set only")
for n,h in expected.items():pin(actual[n],h)
p=Path("src/io/opencore/voxelpreview")
gen=out/"generated";subprocess.run([sys.executable,str(r/"make-ui.py"),str(base),str(gen)],check=True)
a=out/"android";shutil.copytree(base,a)
names=("FiniteScene3DManualActivity.java","FiniteScene3DManualSession.java","FiniteScene3DInteractiveTicker.java")
for n in names:pin(gen/n,sha(r/p/n));shutil.copyfile(gen/n,a/p/n)
def files(d):return {str(f.relative_to(d)):sha(f) for f in d.rglob("*") if f.is_file()}
x,y=files(base),files(a);added={str(p/names[2])};changed={str(p/n)for n in names[:2]}
assert set(y)-set(x)==added and not set(x)-set(y) and {k for k in x if x[k]!=y[k]}==changed
(out/"gate.json").write_text(json.dumps({"scope":"future_finite_026_interactive_source_only_version_025","added":{k:y[k]for k in added},"changed":{k:{"old":x[k],"new":y[k]}for k in sorted(changed)},"manifest":y["AndroidManifest.xml"]},sort_keys=True,indent=2)+"\n")
print("PASS exact reviewed .25 source-only rebase: one new ticker, two finite Java replacements; 85 other Java unchanged, manifest unchanged")
