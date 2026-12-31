#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
: "${D224_COMBINED:?verified final combined host directory}" "${OLD_HOST:?exact old74 host classes and test helper libraries}"
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT HUP INT TERM
actual=$(sha256sum "$D224_COMBINED/libvoxelpreview.so"|cut -d' ' -f1)
[ "$actual" = e5841ddde8a2c022c22e593a54b0719dc5ecca60d80497411d83154b13551cfe ]
(cd "$D224_COMBINED" && sha256sum -c "$here/results/host-new-class-pins.sha256")
(cd "$OLD_HOST" && sha256sum -c "$here/results/host-old-pins.sha256")
mkdir "$out/generated" "$out/classes" "$out/fixtures"
python3 "$here/prepare.py" "$out/generated"
cp="$D224_COMBINED/classes:$OLD_HOST/classes"
if command -v javac >/dev/null;then compiler=javac;else compiler='java -m jdk.compiler/com.sun.tools.javac.Main';fi
base="$here/../multi-y-editable-ui-3d";old="$here/../original-scene-android-egl-loop"
if [ -n "${ANDROID_JAR:-}" ]; then
 mkdir "$out/sdk"
 # Compile source shape only against existing exact JNI declaration; no APK,
 # load or rebind of native library. Future combined Android must use the
 # approved one-DSO binding, not this standalone fixture's library literal.
 $compiler -encoding UTF-8 -source 8 -target 8 -cp "$ANDROID_JAR" -d "$out/sdk" "$out/generated/"*.java "$here/EditableScene3DExecution.java" "$here/EditableScene3DJniCalls.java" "$here/EditableScene3DCpuPort.java" "$here/EditableScene3DOwnerPort.java" "$here/../multi-y-editable-jni/tests/io/opencore/voxelpreview/EditableScene3DPreview.java"
 echo "PASS Android SDK source-only Java8 glue compilation (no Activity/APK)"
fi
$compiler -encoding UTF-8 -cp "$cp" -d "$out/classes" "$out/generated/"*.java "$here/"*.java "$base/EditableScene3DInfoTest.java" "$base/EditableScene3DRouteTest.java" "$base/EditableScene3DHostRouteTest.java" "$old/EglOwnerLoopTest.java" "$old/AndroidDisplayRef.java"
java -cp "$out/classes:$cp" io.opencore.voxelpreview.EditableScene3DInfoTest
java -cp "$out/classes:$cp" io.opencore.voxelpreview.EditableScene3DRouteTest
java -cp "$out/classes:$cp" io.opencore.voxelpreview.EglOwnerLoopTest
java -cp "$out/classes:$cp" io.opencore.voxelpreview.EditableScene3DOwnerGlueFakeTest
mkdir "$out/fixtures/old-core"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
java -Xcheck:jni -Djava.library.path="$D224_COMBINED:$OLD_HOST" -cp "$out/classes:$cp" io.opencore.voxelpreview.EditableScene3DHostRouteTest "$out/fixtures/old-core"
java -Xcheck:jni -Djava.library.path="$D224_COMBINED:$OLD_HOST" -cp "$out/classes:$cp" io.opencore.voxelpreview.EditableScene3DOwnerGlueHostTest "$out/fixtures"
