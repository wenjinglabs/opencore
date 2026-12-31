#!/usr/bin/env bash
# Actual Java -> JNI -> Rust safe typed core, without GL context/game display.
set -euo pipefail
if [[ $# != 1 ]]; then echo 'usage: run-host.sh OUTDIR' >&2; exit 2; fi
root="$(cd "$(dirname "$0")/.." && pwd)"; native="$root/native"
qa="$root/typed-inspector-qa"; streaming="$root/../streaming-android-preview"; editable="$root/../streaming-editable-android"; mkdir -p "$1"; out="$(realpath "$1")"
: "${RUSTC:?verified rustc}" "${NDK:?verified Android NDK root}"
JAVAC="${JAVAC:-javac}"; JAVA="${JAVA:-java}"; CC="${CC:-cc}"
mkdir -p "$out/include" "$out/classes"
# JNI header is VM-neutral and uses standard fixed-width C types. Copy only
# this verified SDK header so Android sysroot does not shadow host libc.
cp "$NDK/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/include/jni.h" "$out/include/"
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0)
"$RUSTC" "${flags[@]}" --crate-name typed_core_safe --crate-type rlib "$native/typed_core_safe.rs" -o "$out/libtyped_core_safe.rlib"
link=(--extern "typed_core_safe=$out/libtyped_core_safe.rlib" -L "dependency=$out")
"$RUSTC" "${flags[@]}" "${link[@]}" --test "$native/lib.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/core-tests"
"$out/core-tests" --test-threads=1
"$RUSTC" "${flags[@]}" "${link[@]}" --crate-name voxelpreview --crate-type staticlib "$native/lib.rs" -o "$out/libvoxelpreview.a"
# Compile the exact streaming owner/controller/renderer and host unit gates.
"$RUSTC" "${flags[@]}" -Coverflow-checks=yes -Awarnings --test "$streaming/native/lib.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/streaming-tests"
"$out/streaming-tests" --test-threads=1
"$RUSTC" "${flags[@]}" -Coverflow-checks=yes -Awarnings --crate-name streaming_preview --crate-type staticlib "$streaming/native/lib.rs" -o "$out/libstreaming_preview.a"
python3 "$editable/native/generate.py"
"$RUSTC" "${flags[@]}" -Coverflow-checks=yes -Awarnings --crate-name editable_streaming --crate-type staticlib "$editable/native/lib.rs" -o "$out/libeditable_streaming.a"
# Host-only exact reviewed 3D bridge, linked into the same production-shaped DSO.
scene="$root/../original-scene-present-jni-3d"; scene_base="$root/../original-scene-jni-3d"
scene_tmp="$(mktemp -d "$out/scene3-source.XXXXXXXX")"; scene_gen="$scene_tmp/generated"
python3 "$scene/prepare.py" "$scene_gen"
"$RUSTC" "${flags[@]}" -Coverflow-checks=yes -Awarnings --cfg service_fault --crate-name scene3_preview --crate-type staticlib "$scene_gen/lib.rs" -o "$out/libscene3_preview.a"
# Exact reviewed editable multi-Y SWD2, test flags never in Android build.
edit3="$root/../multi-y-editable-jni"; edit3_gen="$scene_tmp/edit3-generated"
python3 "$edit3/prepare.py" "$edit3_gen"
"$RUSTC" "${flags[@]}" -Coverflow-checks=yes -Awarnings --cfg scene_edit_jni_test --cfg service_fault --crate-name editable_scene3d --crate-type staticlib "$edit3_gen/lib.rs" -o "$out/libeditable_scene3d.a"
# Host-only helper symbols only in expanded test map; Android map exact100.
python3 "$scene/tests/host-map.py" "$native/exports.map" "$out/scene3-host.map"
"$CC" -Wall -Wextra -Werror -O2 -fPIC -shared -DSCENE_HOST_TEST -DEDIT3_HOST_TEST -I "$out/include" "$native/jni.c" "$streaming/native/jni.c" "$editable/native/jni.c" "$scene_gen/jni.c" "$scene_base/tests/host-egl.c" "$scene/tests/present-egl.c" "$edit3/native/jni.c" "$edit3/tests/egl.c" "$out/libvoxelpreview.a" "$out/libstreaming_preview.a" "$out/libeditable_streaming.a" "$out/libscene3_preview.a" "$out/libeditable_scene3d.a" \
 -l:libGLESv2.so.2 -l:libEGL.so.1 -ldl -lm -lpthread "-Wl,--no-undefined,--gc-sections,--version-script=$out/scene3-host.map" -o "$out/libvoxelpreview.so"
"$JAVAC" -encoding UTF-8 -d "$out/classes" "$qa"/java/io/opencore/voxelpreview/*.java
"$JAVA" -Xcheck:jni -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.TypedSectionInspector

# Host-only test EGL helper, never packaged or linked into Android DSO.
"$CC" -Wall -Wextra -Werror -O2 -fPIC -shared -I "$out/include" "$qa/host-egl.c" "$streaming/tests/host-egl.c" -l:libEGL.so.1 -l:libGLESv2.so.2 -Wl,--no-undefined -o "$out/libhostegl.so"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$JAVA" -Xcheck:jni -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.TypedSectionViewerActivity
"$JAVA" -Xcheck:jni -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.NativeModInspector "$root/../native-mod-manifest/samples/native-demo.nmod"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$JAVA" -Xcheck:jni -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.CreativeMaterialTest
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$JAVA" -Xcheck:jni -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.TypedSlotGameTest

# Same combined DSO used by the production-shaped streaming JNI class. EGL
# helper remains host-only, in libhostegl.so (never in APK or export map).
mkdir -p "$out/streaming-java"
sed 's/System.loadLibrary("streamingpreview")/System.loadLibrary("voxelpreview")/' "$streaming/tests/io/opencore/voxelpreview/StreamingPreviewActivity.java" >"$out/streaming-java/StreamingPreviewActivity.java"
sed 's/System.loadLibrary("streamingpreview")/System.loadLibrary("hostegl")/' "$streaming/tests/io/opencore/voxelpreview/StreamingHostEgl.java" >"$out/streaming-java/StreamingHostEgl.java"
cp "$streaming/tests/io/opencore/voxelpreview/StreamingHostTest.java" "$out/streaming-java/"
"$JAVAC" -encoding UTF-8 -cp "$out/classes" -d "$out/classes" "$out/streaming-java/"*.java
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$JAVA" -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.StreamingHostTest

# New explicit original editable route: actual trusted-context JNI and
# cross-process durable save tests, host-only EGL and Context fixtures.
"$CC" -Wall -Wextra -Werror -O2 -fPIC -shared -I "$out/include" "$editable/tests/host-egl.c" -l:libEGL.so.1 -l:libGLESv2.so.2 -Wl,--no-undefined -o "$out/libeditableegl.so"
"$JAVAC" -encoding UTF-8 -cp "$out/classes" -d "$out/classes" "$editable/tests/android/content/Context.java" "$editable/tests/io/opencore/voxelpreview/"*.java "$editable/tests/combined/CombinedEditableIsolationTest.java"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$JAVA" -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.EditableHostTest phase1 "$(mktemp -d "$out/editable-fixture.XXXXXXXX")" 0
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$JAVA" -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.CombinedEditableIsolationTest "$(mktemp -d "$out/editable-isolation.XXXXXXXX")"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$JAVA" -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.Independent "$(mktemp -d "$out/editable-independent.XXXXXXXX")"

# Exact original offscreen and default-pbuffer scene tests against combined DSO.
python3 "$scene/tests/extend-tests.py" "$out/scene3-java" voxelpreview
"$JAVAC" -encoding UTF-8 -cp "$out/classes" -d "$out/classes" "$out/scene3-java/"*.java
for name in Scene3DHostTest Scene3DIndependent Scene3DPresentHostTest; do
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$JAVA" -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" "io.opencore.voxelpreview.$name"
done
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$JAVA" -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.CombinedSceneIsolationTest "$(mktemp -d "$out/scene3-isolation.XXXXXXXX")"

# Exact new route in the same actual host DSO, legacy tests above already ran.
mkdir "$out/edit3-java"
for f in "$edit3/tests/io/opencore/voxelpreview/"*.java; do
 sed 's/System.loadLibrary("editable3d")/System.loadLibrary("voxelpreview")/' "$f" >"$out/edit3-java/$(basename "$f")"
done
"$JAVAC" -encoding UTF-8 -cp "$out/classes" -d "$out/classes" "$out/edit3-java/"*.java "$edit3/tests/combined/CombinedEditable3DIsolationTest.java"
for name in Editable3DHostTest IndependentProfiles CombinedEditable3DIsolationTest; do
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$JAVA" -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" "io.opencore.voxelpreview.$name" "$(mktemp -d "$out/edit3-fixture.XXXXXXXX")"
done
