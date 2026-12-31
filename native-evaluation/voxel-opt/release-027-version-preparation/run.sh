#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P);ne=$(cd "$here/../.." && pwd -P)
: "${TOOLS:?exact restored tools}" "${METRICS_ANDROID:?exact reviewed 89 Java .26 optional metrics}" "${PREVIOUS_026:?exact prior .26 candidate overlay}" "${FINITE_HOST:?selected combined126 host}" "${FINITE_HOST_HELPER:?host-only JNI classes}"
export PATH="$TOOLS:$PATH"
out=${OUT:-$(mktemp -d)};mkdir -p "$out";[[ -z "$(ls -A "$out")" ]]
python3 -B "$here/prepare.py" "$METRICS_ANDROID" "$PREVIOUS_026" "$out/version"
st="$out/version";a="$st/android";s="$a/src/io/opencore/voxelpreview"
python3 -B "$st/metrics-tests/verify_wiring.py" "$METRICS_ANDROID" "$a"
# Audit every actual reporting producer's existing installed-version source
# and exact untouched Android tree except narrow literals.
python3 - "$METRICS_ANDROID" "$a" <<'PY'
import hashlib,sys,xml.etree.ElementTree as E
from pathlib import Path
b,a=map(Path,sys.argv[1:]);p=Path("src/io/opencore/voxelpreview")
def files(x):return {str(f.relative_to(x)):hashlib.sha256(f.read_bytes()).hexdigest() for f in x.rglob("*") if f.is_file()}
x,y=files(b),files(a);assert set(x)==set(y)
assert {k for k in x if x[k]!=y[k]}=={"AndroidManifest.xml",str(p/"ManualFeedback.java"),str(p/"FeedbackPanel.java"),str(p/"FiniteContinuousMetrics.java")}
assert (a/"AndroidManifest.xml").read_text()==(b/"AndroidManifest.xml").read_text().replace('versionCode="26"','versionCode="27"',1).replace('versionName="0.26.0"','versionName="0.27.0"',1)
m=E.parse(a/"AndroidManifest.xml").getroot();n="{http://schemas.android.com/apk/res/android}"
assert m.get("package")=="io.opencore.voxelpreview" and m.get(n+"versionCode")=="27" and m.get(n+"versionName")=="0.27.0"
assert len(m.findall("application/activity"))==9 and not m.findall("uses-permission")
def get(k):return (a/p/(k+".java")).read_text()
M=get("MainActivity");assert "getPackageInfo(app.getPackageName(),0).versionName" in M and '.put("app_version",version==null?"unknown":version)' in M and "SustainedReport.encode(version,record.timing,record.resources)" in M
assert "getPackageInfo(getPackageName(),0).versionName" in get("StreamingPreviewActivity")
assert "getPackageInfo(ctx.getPackageName(),0).versionName" in get("BenchmarkPlanDocuments")
assert 'str(b,"app_version",r.plan.appVersion)' in get("BenchmarkReport")
assert "getPackageInfo(c.getPackageName(),0).versionName" in get("FeedbackPanel")
assert '"0.26.0".equals(v)||prospectiveLocalVersion(v)' in get("ManualFeedback") and 'return "0.27.0".equals(v);' in get("ManualFeedback")
assert "getPackageManager().getPackageInfo(getPackageName(),0).versionName" in get("FiniteScene3DManualActivity")
assert get("FiniteContinuousMetrics")==((b/p/"FiniteContinuousMetrics.java").read_text().replace('static final String VERSION="0.26.0";','static final String VERSION="0.27.0";',1))
print("PASS exact .27 version-only producer/manifest; 86 other Java unchanged")
PY
cp -a "$METRICS_ANDROID" "$out/negative"
printf '// extra class\n' > "$out/negative/src/io/opencore/voxelpreview/Unexpected.java"
if python3 -B "$here/prepare.py" "$out/negative" "$PREVIOUS_026" "$out/deny-extra" 2>/dev/null;then exit 1;fi
rm "$out/negative/src/io/opencore/voxelpreview/Unexpected.java"
printf '\n// changed\n' >> "$out/negative/src/io/opencore/voxelpreview/FiniteScene3DInfo.java"
if python3 -B "$here/prepare.py" "$out/negative" "$PREVIOUS_026" "$out/deny-change" 2>/dev/null;then exit 1;fi
if python3 -B "$here/prepare.py" "$METRICS_ANDROID" "$PREVIOUS_026" "$METRICS_ANDROID/nested" 2>/dev/null;then exit 1;fi
cp -a "$PREVIOUS_026" "$out/negative-prev";printf '\n# changed\n' >> "$out/negative-prev/overlay/native-evaluation/voxel-opt/triage/triage.py"
if python3 -B "$here/prepare.py" "$METRICS_ANDROID" "$out/negative-prev" "$out/deny-overlay" 2>/dev/null;then exit 1;fi
echo 'PASS four hostile .27 rebase denials'
mkdir "$out/sdk" "$out/dex"
find "$a/src" -name '*.java' | LC_ALL=C sort > "$out/sdk-list"
"$TOOLS/javac" -encoding UTF-8 -source 8 -target 8 -cp "$TOOLS/sdk/android.jar" -d "$out/sdk" @"$out/sdk-list"
find "$out/sdk" -name '*.class' | LC_ALL=C sort > "$out/class-list"
"$TOOLS/sdk/build-tools/d8" --release --min-api 29 --lib "$TOOLS/sdk/android.jar" --output "$out/dex" @"$out/class-list"
echo "PASS prospective original-ID .27 89 Java SDK35/D8 release compile-only $(wc -c < "$out/dex/classes.dex")B (not signed APK)"
sha256sum "$out/dex/classes.dex"
OUT="$out" bash "$here/run-tests.sh"
