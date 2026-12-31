#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd);base="$here/.."
: "${ANDROID_JAR:?Android SDK35 android.jar}"
android="${BASE_ANDROID:-$base/voxel-opt/android}"
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT HUP INT TERM
python3 -B "$here/prepare.py" "$android" "$out"
python3 -B "$here/verify_wiring.py" "$android" "$out/android"
if command -v javac >/dev/null 2>&1;then compiler=javac;else compiler='java -m jdk.compiler/com.sun.tools.javac.Main';fi
find "$out/android/src" -name '*.java' |sort > "$out/src.txt"
$compiler -encoding UTF-8 -source 8 -target 8 -cp "$ANDROID_JAR" -d "$out/sdk" @"$out/src.txt"
echo "PASS exact full candidate SDK35 Java8 compile ($(wc -l <"$out/src.txt") Java sources), no manifest/version/APK change"
if [ -n "${D8:-}" ];then
 mkdir "$out/dex"
 java -m jdk.jartool/sun.tools.jar.Main --create --file "$out/classes.jar" -C "$out/sdk" .
 "$D8" --min-api 29 --lib "$ANDROID_JAR" --output "$out/dex" "$out/classes.jar"
 test -s "$out/dex/classes.dex"
 echo "PASS scratch DEX compile only, $(wc -c <"$out/dex/classes.dex") bytes; no APK/sign/install"
fi
glue="$base/multi-y-editable-owner-route-glue";route="$base/multi-y-editable-ui-3d";manual="$base/multi-y-editable-manual-session";driver="$base/multi-y-editable-interactive";old="$base/multi-y-editable-manual-android";gen="$out/generated";stage="$out/android/src/io/opencore/voxelpreview"
mkdir "$out/classes"
$compiler -encoding UTF-8 -d "$out/classes" "$gen/"*.java "$glue/EditableScene3DExecution.java" "$glue/EditableScene3DCpuPort.java" "$glue/EditableScene3DOwnerPort.java" "$glue/EditableScene3DOwnerGlueFakeTest.java" "$route/EditableScene3DInfoTest.java" "$manual/EditableScene3DManualSessionTest.java" "$stage/EditableScene3DInteractiveTicker.java" "$driver/EditableScene3DInteractiveTickerTest.java" "$here/EditableInteractiveTouchTest.java"
for test in EditableScene3DManualSessionTest EditableScene3DInteractiveTickerTest EditableInteractiveTouchTest;do java -cp "$out/classes" io.opencore.voxelpreview.$test;done
if [ -n "${D224_COMBINED:-}" ];then
 : "${OLD_HOST:?exact prior old74 host proof}"
 [ "$(sha256sum "$D224_COMBINED/libvoxelpreview.so"|cut -d' ' -f1)" = e5841ddde8a2c022c22e593a54b0719dc5ecca60d80497411d83154b13551cfe ]
 (cd "$D224_COMBINED" && sha256sum -c "$glue/results/host-new-class-pins.sha256")
 (cd "$OLD_HOST" && sha256sum -c "$glue/results/host-old-pins.sha256")
 cp="$D224_COMBINED/classes:$OLD_HOST/classes"
 $compiler -encoding UTF-8 -cp "$out/classes:$cp" -d "$out/classes" "$glue/EditableScene3DJniCalls.java" "$glue/EditableScene3DOwnerGlueHostTest.java" "$manual/EditableScene3DManualSessionHostTest.java" "$driver/EditableScene3DInteractiveHostTest.java" "$here/EditableInteractiveTouchHostTest.java" "$stage/EditableScene3DForm.java" "$stage/EditableScene3DManualIntent.java" "$stage/WorldSlotGate.java" "$old/tests/EditableScene3DManualActivityFlowHostTest.java" "$old/tests/EditableScene3DLauncherHandoffHostTest.java"
 for test in EditableScene3DManualSessionHostTest EditableScene3DInteractiveHostTest EditableInteractiveTouchHostTest EditableScene3DManualActivityFlowHostTest EditableScene3DLauncherHandoffHostTest;do
  w="$out/$test";mkdir "$w"
  EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$D224_COMBINED:$OLD_HOST" -cp "$out/classes:$cp" io.opencore.voxelpreview.$test "$w"
 done
fi
