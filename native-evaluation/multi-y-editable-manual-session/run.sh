#!/bin/sh
# Source-only explicit UI coordinator. Actual host optional; no Android install.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd);base="$here/.."
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT HUP INT TERM
mkdir "$out/gen" "$out/classes"
python3 -B "$here/prepare.py" "$out/gen"
if command -v javac >/dev/null 2>&1;then compiler=javac;else compiler='java -m jdk.compiler/com.sun.tools.javac.Main';fi
glue="$base/multi-y-editable-owner-route-glue";route="$base/multi-y-editable-ui-3d";old="$base/original-scene-android-egl-loop"
if [ -n "${ANDROID_JAR:-}" ];then
 mkdir "$out/sdk"
 $compiler -encoding UTF-8 -source 8 -target 8 -cp "$ANDROID_JAR" -d "$out/sdk" "$out/gen/"*.java "$glue/EditableScene3DExecution.java" "$glue/EditableScene3DCpuPort.java" "$glue/EditableScene3DOwnerPort.java" "$glue/EditableScene3DJniCalls.java" "$base/multi-y-editable-jni/tests/io/opencore/voxelpreview/EditableScene3DPreview.java" "$here/EditableScene3DManualSession.java" "$here/EditableScene3DEntryHandoff.java"
 echo 'PASS Android SDK Java8 source-only explicit UI coordinator (no Activity/APK/run)'
fi
$compiler -encoding UTF-8 -d "$out/classes" "$out/gen/"*.java "$glue/EditableScene3DExecution.java" "$glue/EditableScene3DCpuPort.java" "$glue/EditableScene3DOwnerPort.java" "$glue/EditableScene3DOwnerGlueFakeTest.java" "$route/EditableScene3DInfoTest.java" "$here/EditableScene3DManualSession.java" "$here/EditableScene3DEntryHandoff.java" "$here/EditableScene3DManualSessionTest.java"
java -cp "$out/classes" io.opencore.voxelpreview.EditableScene3DManualSessionTest
if [ -n "${D224_COMBINED:-}" ];then
 : "${OLD_HOST:?exact prior old74 host proof}"
 [ "$(sha256sum "$D224_COMBINED/libvoxelpreview.so"|cut -d' ' -f1)" = e5841ddde8a2c022c22e593a54b0719dc5ecca60d80497411d83154b13551cfe ]
 (cd "$D224_COMBINED" && sha256sum -c "$glue/results/host-new-class-pins.sha256")
 (cd "$OLD_HOST" && sha256sum -c "$glue/results/host-old-pins.sha256")
 cp="$D224_COMBINED/classes:$OLD_HOST/classes"
 $compiler -encoding UTF-8 -cp "$out/classes:$cp" -d "$out/classes" "$glue/EditableScene3DJniCalls.java" "$glue/EditableScene3DOwnerGlueHostTest.java" "$here/EditableScene3DManualSessionHostTest.java"
 mkdir "$out/actual"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$D224_COMBINED:$OLD_HOST" -cp "$out/classes:$cp" io.opencore.voxelpreview.EditableScene3DManualSessionHostTest "$out/actual"
fi
