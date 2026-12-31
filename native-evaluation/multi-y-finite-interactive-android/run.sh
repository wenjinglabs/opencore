#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P);ne=$(cd "$here/.." && pwd -P)
: "${TOOLS:?restored JDK21 SDK35}" "${BASE_ANDROID:?reviewed .25 original-ID input}" "${FINITE_HOST:?selected combined126 host}" "${FINITE_HOST_HELPER:?exact test-only helper directory}"
out=${OUT:-$(mktemp -d)};mkdir -p "$out";[[ -z "$(ls -A "$out")" ]]
python3 -B "$here/prepare.py" "$BASE_ANDROID" "$out/stage"
a="$out/stage/android";s="$a/src/io/opencore/voxelpreview"
python3 -B "$here/tests/verify_wiring.py" "$BASE_ANDROID" "$a"
# Safe hostile rebase checks on disposable source copies only.
cp -a "$BASE_ANDROID" "$out/negative";n="$out/negative"
printf '// extra class\n' > "$n/src/io/opencore/voxelpreview/Unexpected.java"
if python3 -B "$here/prepare.py" "$n" "$out/deny-extra" 2>/dev/null;then exit 1;fi
rm "$n/src/io/opencore/voxelpreview/Unexpected.java"
printf '\n// altered\n' >> "$n/src/io/opencore/voxelpreview/FiniteScene3DInfo.java"
if python3 -B "$here/prepare.py" "$n" "$out/deny-change" 2>/dev/null;then exit 1;fi
if python3 -B "$here/prepare.py" "$n" "$n/nested" 2>/dev/null;then exit 1;fi
echo 'PASS 3 hostile exact-rebase denials: extra source, altered paired authority, nested destination'
mkdir "$out/sdk" "$out/dex" "$out/host"
find "$a/src" -name '*.java' | LC_ALL=C sort > "$out/sdk-list"
"$TOOLS/javac" -source 8 -target 8 -encoding UTF-8 -cp "$TOOLS/sdk/android.jar" -d "$out/sdk" @"$out/sdk-list"
find "$out/sdk" -name '*.class' | LC_ALL=C sort > "$out/class-list"
"$TOOLS/sdk/build-tools/d8" --release --min-api 29 --lib "$TOOLS/sdk/android.jar" --output "$out/dex" @"$out/class-list"
echo "PASS exact 88 Java roots SDK35 / D8 release $(wc -c < "$out/dex/classes.dex")B; no APK/signing"
(cd "$FINITE_HOST" && printf '%s  %s\n' eb8ec04253988a3bb0ca1e242363aa5b703cf7a6ba5995b8d72d2f5a501bd6dd libvoxelpreview.so | sha256sum -c -)
(cd "$FINITE_HOST_HELPER" && printf '%s  %s\n' 74324b0c0f2c4dbea3b1b34bf0db40bd46ff123f00d416b946e4eeec81cca9da classes/io/opencore/voxelpreview/FiniteScene3DHostEgl.class ac0a46f6a97e05c2ed8923721dc0f14a64fd0b3697d607686eedf754acbdddf0 classes/android/content/Context.class | sha256sum -c -)
f="$ne/multi-y-finite-ui";b="$ne/multi-y-finite-android/tests"
find "$s" -maxdepth 1 -name 'FiniteScene3D*.java' ! -name '*ManualActivity.java' | LC_ALL=C sort > "$out/host-list"
printf '%s\n' "$s/EglOwnerLoop.java" "$s/StreamingEntryGate.java" "$s/EditableScene3DInfo.java" "$s/Scene3DTouchInput.java" "$ne/multi-y-editable-ui-3d/EditableScene3DInfoTest.java" "$f/FiniteScene3DInfoTest.java" "$f/FiniteScene3DManualSessionTest.java" "$f/FiniteScene3DManualSessionHostTest.java" "$b/FiniteScene3DManualFormIntentTest.java" "$b/FiniteScene3DManualActivityFlowHostTest.java" "$here/tests/FiniteScene3DInteractiveTickerTest.java" "$here/tests/FiniteScene3DInteractiveHostTest.java" >> "$out/host-list"
cp="$out/host:$FINITE_HOST_HELPER/classes"
"$TOOLS/javac" -encoding UTF-8 -cp "$FINITE_HOST_HELPER/classes" -d "$out/host" @"$out/host-list"
for c in FiniteScene3DInfoTest FiniteScene3DManualSessionTest FiniteScene3DManualFormIntentTest FiniteScene3DInteractiveTickerTest;do java -cp "$cp" "io.opencore.voxelpreview.$c";done
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
for i in 1 2 3;do
 mkdir "$out/actual-$i"
 java -Xcheck:jni -Djava.library.path="$FINITE_HOST:$FINITE_HOST_HELPER" -cp "$cp" io.opencore.voxelpreview.FiniteScene3DInteractiveHostTest "$out/actual-$i"
done
mkdir "$out/old-player" "$out/old-session"
java -Xcheck:jni -Djava.library.path="$FINITE_HOST:$FINITE_HOST_HELPER" -cp "$cp" io.opencore.voxelpreview.FiniteScene3DManualActivityFlowHostTest "$out/old-player"
java -Xcheck:jni -Djava.library.path="$FINITE_HOST:$FINITE_HOST_HELPER" -cp "$cp" io.opencore.voxelpreview.FiniteScene3DManualSessionHostTest "$out/old-session"
echo 'PASS isolated finite interactive candidate + exact manual old gates, host-only'
