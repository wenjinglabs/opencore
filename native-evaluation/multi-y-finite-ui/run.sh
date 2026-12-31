#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd);base="$here/.."
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT HUP INT TERM
mkdir "$out/gen" "$out/classes"
python3 -B "$here/prepare.py" "$out/gen"
(cd "$out/gen" && sha256sum -c "$here/results/generated.sha256")
if command -v javac >/dev/null 2>&1;then compiler=javac;else compiler='java -m jdk.compiler/com.sun.tools.javac.Main';fi
ui="$out/gen"
# Java 8 source-only candidate compilation. Existing F256 declarations
# only, no Activity/manifest/APK or second engine.
if [ -n "${ANDROID_JAR:-}" ];then
 mkdir "$out/sdk"
 $compiler -encoding UTF-8 -source 8 -target 8 -cp "$ANDROID_JAR" -d "$out/sdk" "$ui/EglOwnerLoop.java" "$ui/StreamingEntryGate.java" "$ui/FiniteScene3DRoute.java" "$ui/FiniteScene3DExecution.java" "$ui/FiniteScene3DCpuPort.java" "$ui/FiniteScene3DOwnerPort.java" "$ui/FiniteScene3DManualSession.java" "$ui/FiniteScene3DEntryHandoff.java" "$ui/FiniteScene3DJniCalls.java" "$ui/FiniteScene3DPreview.java" "$here/FiniteScene3DInfo.java" "$here/FiniteScene3DActionProof.java"
 echo 'PASS Android SDK Java8 F256 typed source-only session (no Activity/APK)'
fi
$compiler -encoding UTF-8 -d "$out/classes" "$ui/EglOwnerLoop.java" "$ui/StreamingEntryGate.java" "$ui/FiniteScene3DRoute.java" "$ui/FiniteScene3DExecution.java" "$ui/FiniteScene3DCpuPort.java" "$ui/FiniteScene3DOwnerPort.java" "$ui/FiniteScene3DManualSession.java" "$ui/FiniteScene3DEntryHandoff.java" "$ui/EditableScene3DInfo.java" "$base/multi-y-editable-ui-3d/EditableScene3DInfoTest.java" "$here/FiniteScene3DInfo.java" "$here/FiniteScene3DActionProof.java" "$here/FiniteScene3DInfoTest.java" "$here/FiniteScene3DManualSessionTest.java"
java -cp "$out/classes" io.opencore.voxelpreview.FiniteScene3DInfoTest
java -cp "$out/classes" io.opencore.voxelpreview.FiniteScene3DManualSessionTest
host_run(){
 host="$1";type="$2";p="$out/$type";mkdir "$p" "$p/classes" "$p/base" "$p/profiles" "$p/session"
 case "$type" in
  standalone)
   lib=libfinite3d.so;libh=ceb848007650439dab2c46a5a8f049f653682c516a3365fc5ec6385492b5c2c9
   preview=ee65564ea11ca302e551e5406671b1b57a34281684d64fd3c2962e264dab1238
   egl=c08f2a04033b0bf6535b16c9b855aabe2392d19dea8a48e25eb16ccf87a4475a;;
  shared)
   lib=libscene3shared.so;libh=72d1e82a6e6f509c06806ceb13c0b5b3e7e0fd54cec9871e9bd2af7413fb6a8b
   preview=9c603cedbcfb18fac6db0f4e9aa848ccb36431c7e0079a3fe4b815c8c484d56f
   egl=dff1df9bec61c9ac550e52f5e6dbb5d4ba8f92e6d0447370192852d1d47d321f;;
  *) exit 2;;
 esac
 printf 'F256 %s exact pinned host\n' "$type"
 (cd "$host" && printf '%s  %s\n' "$libh" "$lib" "$preview" classes/io/opencore/voxelpreview/FiniteScene3DPreview.class "$egl" classes/io/opencore/voxelpreview/FiniteScene3DHostEgl.class ac0a46f6a97e05c2ed8923721dc0f14a64fd0b3697d607686eedf754acbdddf0 classes/android/content/Context.class | sha256sum -c -)
 # Use exact host's library-loading Java declarations, not the SDK compile's
 # standalone declaration in shared mode. Same new route/control bytes.
 $compiler -encoding UTF-8 -cp "$out/classes:$host/classes" -d "$p/classes" "$ui/FiniteScene3DJniCalls.java" "$ui/Finite3DHostTest.java" "$ui/ReviewerFiniteProfiles.java" "$here/FiniteScene3DActualProbe.java" "$here/FiniteScene3DManualSessionHostTest.java"
 cp="$p/classes:$out/classes:$host/classes"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$host" -cp "$cp" io.opencore.voxelpreview.FiniteScene3DActualProbe baseline "$p/base"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$host" -cp "$cp" io.opencore.voxelpreview.FiniteScene3DActualProbe profiles "$p/profiles"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$host" -cp "$cp" io.opencore.voxelpreview.FiniteScene3DManualSessionHostTest "$p/session"
}
if [ -n "${F256_HOST:-}" ];then host_run "$F256_HOST" standalone;fi
if [ -n "${F256_SHARED_HOST:-}" ];then host_run "$F256_SHARED_HOST" shared;fi
