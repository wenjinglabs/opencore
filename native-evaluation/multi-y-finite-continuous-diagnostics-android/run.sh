#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P);ne=$(cd "$here/.." && pwd -P)
: "${TOOLS:?restored SDK35}" "${BASE_ANDROID:?reviewed 0.26 original-ID}" "${FINITE_HOST:?selected combined126}" "${FINITE_HOST_HELPER:?test-only fixtures}"
out=${OUT:-$(mktemp -d)};mkdir -p "$out";[[ -z "$(ls -A "$out")" ]]
python3 -B "$here/prepare.py" "$BASE_ANDROID" "$out/stage"
a="$out/stage/android";s="$a/src/io/opencore/voxelpreview"
python3 -B "$here/tests/verify_wiring.py" "$BASE_ANDROID" "$a"
cp -a "$BASE_ANDROID" "$out/negative";n="$out/negative"
printf '// extra class\n' > "$n/src/io/opencore/voxelpreview/Unexpected.java"
if python3 -B "$here/prepare.py" "$n" "$out/deny-extra" 2>/dev/null;then exit 1;fi
rm "$n/src/io/opencore/voxelpreview/Unexpected.java"
printf '\n// altered\n' >> "$n/src/io/opencore/voxelpreview/FiniteScene3DInfo.java"
if python3 -B "$here/prepare.py" "$n" "$out/deny-change" 2>/dev/null;then exit 1;fi
if python3 -B "$here/prepare.py" "$BASE_ANDROID" "$BASE_ANDROID/nested" 2>/dev/null;then exit 1;fi
echo 'PASS 3 hostile rebase denials'
mkdir "$out/sdk" "$out/dex" "$out/host" "$out/reports"
find "$a/src" -name '*.java' | LC_ALL=C sort > "$out/sdk-list"
"$TOOLS/javac" -source 8 -target 8 -encoding UTF-8 -cp "$TOOLS/sdk/android.jar" -d "$out/sdk" @"$out/sdk-list"
find "$out/sdk" -name '*.class' | LC_ALL=C sort > "$out/class-list"
"$TOOLS/sdk/build-tools/d8" --release --min-api 29 --lib "$TOOLS/sdk/android.jar" --output "$out/dex" @"$out/class-list"
echo "PASS exact 89 Java roots SDK35 / D8 release $(wc -c < "$out/dex/classes.dex")B; source-only no APK/signing"
sha256sum "$out/dex/classes.dex"
(cd "$FINITE_HOST" && printf '%s  %s\n' eb8ec04253988a3bb0ca1e242363aa5b703cf7a6ba5995b8d72d2f5a501bd6dd libvoxelpreview.so | sha256sum -c -)
(cd "$FINITE_HOST_HELPER" && printf '%s  %s\n' 74324b0c0f2c4dbea3b1b34bf0db40bd46ff123f00d416b946e4eeec81cca9da classes/io/opencore/voxelpreview/FiniteScene3DHostEgl.class ac0a46f6a97e05c2ed8923721dc0f14a64fd0b3697d607686eedf754acbdddf0 classes/android/content/Context.class | sha256sum -c -)
f="$ne/multi-y-finite-ui";b="$ne/multi-y-finite-android/tests";i="$ne/multi-y-finite-interactive-android/tests"
find "$s" -maxdepth 1 \( -name 'FiniteScene3D*.java' -o -name 'FiniteContinuousMetrics.java' \) ! -name '*ManualActivity.java' | LC_ALL=C sort > "$out/host-list"
printf '%s\n' "$s/EglOwnerLoop.java" "$s/StreamingEntryGate.java" "$s/EditableScene3DInfo.java" "$s/Scene3DTouchInput.java" "$ne/multi-y-editable-ui-3d/EditableScene3DInfoTest.java" "$f/FiniteScene3DInfoTest.java" "$f/FiniteScene3DManualSessionTest.java" "$f/FiniteScene3DManualSessionHostTest.java" "$b/FiniteScene3DManualFormIntentTest.java" "$b/FiniteScene3DManualActivityFlowHostTest.java" "$i/FiniteScene3DInteractiveTickerTest.java" "$i/FiniteScene3DInteractiveHostTest.java" "$here/tests/FiniteContinuousMetricsTest.java" "$here/tests/FiniteContinuousMetricsTickerTest.java" "$here/tests/FiniteContinuousMetricsHostTest.java" >> "$out/host-list"
cp="$out/host:$FINITE_HOST_HELPER/classes"
"$TOOLS/javac" -encoding UTF-8 -cp "$FINITE_HOST_HELPER/classes" -d "$out/host" @"$out/host-list"
for c in FiniteScene3DInfoTest FiniteScene3DManualSessionTest FiniteScene3DManualFormIntentTest FiniteScene3DInteractiveTickerTest;do java -cp "$cp" "io.opencore.voxelpreview.$c";done
java -cp "$cp" io.opencore.voxelpreview.FiniteContinuousMetricsTest "$out/reports"
java -cp "$cp" io.opencore.voxelpreview.FiniteContinuousMetricsTickerTest "$out/reports"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
for i in 1 2 3;do
 mkdir "$out/actual-$i" "$out/diagnostic-$i" "$out/report-$i"
 java -Xcheck:jni -Djava.library.path="$FINITE_HOST:$FINITE_HOST_HELPER" -cp "$cp" io.opencore.voxelpreview.FiniteScene3DInteractiveHostTest "$out/actual-$i"
 java -Xcheck:jni -Djava.library.path="$FINITE_HOST:$FINITE_HOST_HELPER" -cp "$cp" io.opencore.voxelpreview.FiniteContinuousMetricsHostTest "$out/diagnostic-$i" "$out/report-$i"
 cp "$out/report-$i/host-valid.json" "$out/reports/host-valid-$i.json"
 cp "$out/report-$i/host-held-invalid.json" "$out/reports/host-held-invalid-$i.json"
done
mkdir "$out/old-player" "$out/old-session"
java -Xcheck:jni -Djava.library.path="$FINITE_HOST:$FINITE_HOST_HELPER" -cp "$cp" io.opencore.voxelpreview.FiniteScene3DManualActivityFlowHostTest "$out/old-player"
java -Xcheck:jni -Djava.library.path="$FINITE_HOST:$FINITE_HOST_HELPER" -cp "$cp" io.opencore.voxelpreview.FiniteScene3DManualSessionHostTest "$out/old-session"
python3 -B "$here/tests/validate_reports.py" "$out/reports"
worker="$ne/native-preview-telemetry"
(cd "$worker" && printf '%s  %s\n' 91980b1815290c4ac585e70fdecacd3d398b72f4fb1b3709bb6210cb9cad26f3 migrations/0001_native_preview.sql 6745e999e62511ddfec046bf3f1deb8d35c270b85d19853f2624b9577fd48cb1 src/schema.mjs c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc src/worker.mjs | sha256sum -c -)
node "$here/tests/worker_denial.mjs" "$worker" "$out/reports"
echo 'PASS source-only finite continuous diagnostics with current Worker unchanged, no physical phone or timing claim'
