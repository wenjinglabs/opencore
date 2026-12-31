#!/usr/bin/env bash
# Actual existing .23 host regression suites on compact editor candidate.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified rustc}" "${JAVAC:?verified javac}"
if [[ $# != 2 ]];then echo 'usage: build-host.sh EXACT_STAGE OUT' >&2;exit 2;fi
stage="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
(cd "$stage" && sha256sum -c "$h/../scene3-common-023/results/prior-artifacts.sha256" >/dev/null)
python3 "$h/prepare.py" "$stage" "$out/scene"
gen="$out/scene/compact";ro="$out/scene/readonly"
src="$stage/native-evaluation";native="$src/voxel-opt/native";stream="$src/streaming-android-preview";edit="$src/streaming-editable-android";scene="$src/original-scene-present-jni-3d";base="$src/original-scene-jni-3d";edit3="$src/multi-y-editable-jni"
old="$stage/host";flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings)
"$RUSTC" "${flags[@]}" --cfg scene_edit_jni_test --cfg service_fault --crate-name scene3_common --crate-type staticlib "$gen/lib.rs" -o "$out/libscene3_common.a"
cc -Wall -Wextra -Werror -O2 -fPIC -shared -DSCENE_HOST_TEST -DEDIT3_HOST_TEST -I "$old/include" "$native/jni.c" "$stream/native/jni.c" "$edit/native/jni.c" "$ro/jni.c" "$base/tests/host-egl.c" "$scene/tests/present-egl.c" "$edit3/native/jni.c" "$edit3/tests/egl.c" "$old/libvoxelpreview.a" "$old/libstreaming_preview.a" "$old/libeditable_streaming.a" "$out/libscene3_common.a"  -l:libGLESv2.so.2 -l:libEGL.so.1 -ldl -lm -lpthread "-Wl,--no-undefined,--gc-sections,--version-script=$old/scene3-host.map" -o "$out/libvoxelpreview.so"
# Unchanged actual old core and 2D unit gates + existing JNI class fixtures.
"$old/core-tests" --test-threads=1
"$old/streaming-tests" --test-threads=1
mkdir -p "$out/classes";"$JAVAC" -encoding UTF-8 -cp "$old/classes" -d "$out/classes" "$h/../scene3-common-023/tests/SameJvmScene3Common.java"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
cp="$out/classes:$old/classes";libs="$out:$old"
for name in TypedSectionInspector TypedSectionViewerActivity CreativeMaterialTest TypedSlotGameTest StreamingHostTest;do
 java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" "io.opencore.voxelpreview.$name"
done
java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" io.opencore.voxelpreview.NativeModInspector "$src/native-mod-manifest/samples/native-demo.nmod"
java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" io.opencore.voxelpreview.EditableHostTest phase1 "$(mktemp -d "$out/editable.XXXXXXXX")" 0
for name in CombinedEditableIsolationTest Independent;do java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" "io.opencore.voxelpreview.$name" "$(mktemp -d "$out/editable-qa.XXXXXXXX")";done
# Existing original NWP1 finite-demo real JNI, both independent JVMs.
finite_dir="$(mktemp -d "$out/finite-qa.XXXXXXXX")"
for phase in phase1 phase2;do java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" io.opencore.voxelpreview.FiniteDemoGameTest "$phase" "$finite_dir";done
# This earlier independent isolation fixture intentionally reuses other
# host helper caches. Run in its originally separate JVM so a later
# legacy eglTerminate does not invalidate its cached EditableHostEgl config.
java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" io.opencore.voxelpreview.CombinedSceneIsolationTest "$(mktemp -d "$out/scene-isolation.XXXXXXXX")"
java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" io.opencore.voxelpreview.SameJvmScene3Common "$(mktemp -d "$out/common-fixtures.XXXXXXXX")"
