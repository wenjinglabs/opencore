#!/usr/bin/env bash
# Actual standalone candidate RO22/D22426 host JDK/EGL and existing Rust57.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";: "${RUSTC:?}" "${JAVAC:?}" "${JNI_INCLUDE:?}"
root="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
python3 "$h/prepare.py" "$root" "$out/gen"
ne="$root/native-evaluation";ro="$out/gen/readonly-B";ed="$out/gen/edit3-B";r="$ne/original-scene-jni-3d";s="$ne/original-scene-present-jni-3d";e="$ne/multi-y-editable-jni"
flags=(--edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg service_fault)
libs=(-Wl,--no-undefined,--exclude-libs,ALL -l:libEGL.so.1 -l:libGLESv2.so.2 -ldl -lpthread -lm)
"$RUSTC" "${flags[@]}" --crate-name scene3_preview --crate-type staticlib "$ro/lib.rs" -o "$out/ro.a"
"$RUSTC" "${flags[@]}" --cfg scene_edit_jni_test --crate-name editable_scene3d --crate-type staticlib "$ed/lib.rs" -o "$out/ed.a"
cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -DSCENE_HOST_TEST -I"$JNI_INCLUDE" "$ro/jni.c" "$r/tests/host-egl.c" "$s/tests/present-egl.c" "$out/ro.a" "${libs[@]}" -o "$out/libscene3preview.so"
cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -DEDIT3_HOST_TEST -I"$JNI_INCLUDE" "$e/native/jni.c" "$e/tests/egl.c" "$out/ed.a" "${libs[@]}" -o "$out/libeditable3d.so"
python3 "$s/tests/extend-tests.py" "$out/java-ro" scene3preview
rm "$out/java-ro/CombinedSceneIsolationTest.java" # depends on old unrelated JNI; not present in this standalone gate.
mkdir "$out/classes-ro" "$out/classes-ed"
"$JAVAC" -d "$out/classes-ro" "$out/java-ro/"*.java
"$JAVAC" -d "$out/classes-ed" "$e/tests/android/content/Context.java" "$e/tests/io/opencore/voxelpreview/"*.java
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
for name in Scene3DHostTest Scene3DIndependent Scene3DPresentHostTest;do
 java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes-ro" "io.opencore.voxelpreview.$name"
done
for name in Editable3DHostTest IndependentProfiles;do java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes-ed" "io.opencore.voxelpreview.$name" "$(mktemp -d "$out/fixture.XXXXXXXX")";done
"$RUSTC" "${flags[@]}" --test "$ed/main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/tests"
"$out/tests" --test-threads=1 --nocapture
