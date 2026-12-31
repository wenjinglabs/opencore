#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
base="$here/../voxel-opt/android"
tool=${TOOLS:?set TOOLS to restored toolchain}
host=${FINITE_HOST:?set FINITE_HOST to exact selected combined126 host dir}
helper=${FINITE_HOST_HELPER:?set FINITE_HOST_HELPER to exact host fixture dir with classes}
out=${OUT:-$(mktemp -d)}
mkdir -p "$out"
if [ -n "$(ls -A "$out")" ];then echo 'empty OUT required' >&2;exit 2;fi
python3 -B "$here/prepare.py" "$base" "$out/stage"
p="$out/stage";a="$p/android";s="$a/src/io/opencore/voxelpreview"
python3 -B "$here/tests/verify_wiring.py" "$base" "$a"
mkdir "$out/sdk" "$out/dex" "$out/host" "$out/player" "$out/session"
find "$a/src" -name '*.java' | LC_ALL=C sort > "$out/sdk-sources"
"$tool/javac" -source 8 -target 8 -encoding UTF-8 -cp "$tool/sdk/android.jar" -d "$out/sdk" @"$out/sdk-sources"
echo 'PASS full SDK35 Java8 compile of exact87 staged Java roots'
find "$out/sdk" -name '*.class' | LC_ALL=C sort > "$out/sdk-classes"
"$tool/sdk/build-tools/d8" --min-api 29 --lib "$tool/sdk/android.jar" --output "$out/dex" @"$out/sdk-classes"
echo "PASS exact staged Java D8 compile-only $(wc -c < "$out/dex/classes.dex") bytes (no APK/signing)"
(cd "$host" && printf '%s  %s\n' eb8ec04253988a3bb0ca1e242363aa5b703cf7a6ba5995b8d72d2f5a501bd6dd libvoxelpreview.so | sha256sum -c -)
(cd "$helper" && printf '%s  %s\n' 74324b0c0f2c4dbea3b1b34bf0db40bd46ff123f00d416b946e4eeec81cca9da classes/io/opencore/voxelpreview/FiniteScene3DHostEgl.class ac0a46f6a97e05c2ed8923721dc0f14a64fd0b3697d607686eedf754acbdddf0 classes/android/content/Context.class | sha256sum -c -)
find "$s" -maxdepth 1 -name 'FiniteScene3D*.java' ! -name '*ManualActivity.java' | LC_ALL=C sort > "$out/host-sources"
printf '%s\n' "$s/EglOwnerLoop.java" "$s/StreamingEntryGate.java" "$s/EditableScene3DInfo.java" "$here/../multi-y-editable-ui-3d/EditableScene3DInfoTest.java" "$here/../multi-y-finite-ui/FiniteScene3DInfoTest.java" "$here/../multi-y-finite-ui/FiniteScene3DManualSessionTest.java" "$here/../multi-y-finite-ui/FiniteScene3DManualSessionHostTest.java" "$here/tests/FiniteScene3DManualFormIntentTest.java" "$here/tests/FiniteScene3DManualActivityFlowHostTest.java" >> "$out/host-sources"
cp="$out/host:$helper/classes"
"$tool/javac" -encoding UTF-8 -cp "$helper/classes" -d "$out/host" @"$out/host-sources"
java -cp "$cp" io.opencore.voxelpreview.FiniteScene3DManualFormIntentTest
java -cp "$cp" io.opencore.voxelpreview.FiniteScene3DInfoTest
java -cp "$cp" io.opencore.voxelpreview.FiniteScene3DManualSessionTest
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
java -Xcheck:jni -Djava.library.path="$host:$helper" -cp "$cp" io.opencore.voxelpreview.FiniteScene3DManualActivityFlowHostTest "$out/player"
java -Xcheck:jni -Djava.library.path="$host:$helper" -cp "$cp" io.opencore.voxelpreview.FiniteScene3DManualSessionHostTest "$out/session"
echo 'PASS finite source-only exact selected combined host and staged SDK; no Android runtime'
