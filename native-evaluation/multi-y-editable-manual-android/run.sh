#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
: "${ANDROID_JAR:?Android SDK35 android.jar}" 
base="${BASE_ANDROID:-$here/../voxel-opt/android}"
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT HUP INT TERM
python3 -B "$here/integrate.py" "$base" "$out"
python3 -B "$here/tests/source-gate.py" "$out/source" "$base"
python3 -B "$here/tests/integration-gate.py" "$out" "$base"
if command -v javac >/dev/null;then compiler=javac;else compiler='java -m jdk.compiler/com.sun.tools.javac.Main';fi
find "$out/android/src" -name '*.java' |sort > "$out/sources.txt"
$compiler -source 8 -target 8 -encoding UTF-8 -cp "$ANDROID_JAR" -d "$out/classes" @"$out/sources.txt"
echo "PASS exact full candidate SDK35 Java8 source compile ($(wc -l <"$out/sources.txt") Java sources); explicit internal Activity staged, version unchanged, no APK"
if [ -n "${D8:-}" ];then
 mkdir "$out/dex"
 java -m jdk.jartool/sun.tools.jar.Main --create --file "$out/classes.jar" -C "$out/classes" .
 "$D8" --min-api 29 --lib "$ANDROID_JAR" --output "$out/dex" "$out/classes.jar"
 test -s "$out/dex/classes.dex"
 echo "PASS scratch DEX source compile only, $(wc -c <"$out/dex/classes.dex") bytes; no APK/sign/install"
fi
gen="$out/source/generated";src="$here/src/io/opencore/voxelpreview";session="$here/../multi-y-editable-manual-session";route="$here/../multi-y-editable-ui-3d";glue="$here/../multi-y-editable-owner-route-glue"
mkdir "$out/pure"
$compiler -encoding UTF-8 -d "$out/pure" "$gen/EditableScene3DInfo.java" "$gen/EditableScene3DRoute.java" "$src/EditableScene3DForm.java" "$src/EditableScene3DManualIntent.java" "$route/EditableScene3DInfoTest.java" "$here/tests/EditableScene3DManualFormIntentTest.java"
java -cp "$out/pure" io.opencore.voxelpreview.EditableScene3DManualFormIntentTest
ANDROID_JAR="$ANDROID_JAR" D224_COMBINED="${D224_COMBINED:-}" OLD_HOST="${OLD_HOST:-}" "$session/run.sh"
if [ -n "${D224_COMBINED:-}" ];then
 : "${OLD_HOST:?exact old74 helper classes and libraries}"
 [ "$(sha256sum "$D224_COMBINED/libvoxelpreview.so"|cut -d' ' -f1)" = e5841ddde8a2c022c22e593a54b0719dc5ecca60d80497411d83154b13551cfe ]
 (cd "$D224_COMBINED" && sha256sum -c "$glue/results/host-new-class-pins.sha256")
 (cd "$OLD_HOST" && sha256sum -c "$glue/results/host-old-pins.sha256")
 cp="$D224_COMBINED/classes:$OLD_HOST/classes"
 mkdir "$out/actual-classes" "$out/actual-fixture"
 $compiler -encoding UTF-8 -cp "$cp" -d "$out/actual-classes" "$gen/"*.java "$src/EditableScene3DForm.java" "$src/EditableScene3DManualIntent.java" "$glue/EditableScene3DExecution.java" "$glue/EditableScene3DCpuPort.java" "$glue/EditableScene3DOwnerPort.java" "$glue/EditableScene3DJniCalls.java" "$glue/EditableScene3DOwnerGlueHostTest.java" "$session/EditableScene3DManualSession.java" "$session/EditableScene3DManualSessionHostTest.java" "$here/tests/EditableScene3DManualActivityFlowHostTest.java" "$here/tests/EditableScene3DLauncherHandoffHostTest.java" "$base/src/io/opencore/voxelpreview/WorldSlotGate.java" "$session/EditableScene3DEntryHandoff.java"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$D224_COMBINED:$OLD_HOST" -cp "$out/actual-classes:$cp" io.opencore.voxelpreview.EditableScene3DManualActivityFlowHostTest "$out/actual-fixture"
 mkdir "$out/launch-fixture"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$D224_COMBINED:$OLD_HOST" -cp "$out/actual-classes:$cp" io.opencore.voxelpreview.EditableScene3DLauncherHandoffHostTest "$out/launch-fixture"
fi
