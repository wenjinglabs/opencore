#!/usr/bin/env bash
# Actual existing RO22/D22426/F25626 JNI host lifecycle/render tests.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";ne="$(realpath "$h/..")"
: "${RUSTC:?}" "${JAVAC:?}" "${JNI_INCLUDE:?}"
out="$(realpath -m "${1:?new scratch root}")";mkdir -p "$out"
kind="${2:?readonly/editable/finite}";arm="${3:-B}"
g="$out/generated";python3 "$h/prepare.py" "$g" "$kind" "$arm"
flags=(--edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg service_fault --crate-type staticlib)
libs=(-Wl,--no-undefined,--exclude-libs,ALL -l:libEGL.so.1 -l:libGLESv2.so.2 -ldl -lpthread -lm)
mkdir "$out/classes"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
case "$kind" in
readonly)
 r="$ne/original-scene-jni-3d";s="$ne/original-scene-present-jni-3d"
 "$RUSTC" "${flags[@]}" --crate-name scene3_preview "$g/lib.rs" -o "$out/ro.a"
 cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -DSCENE_HOST_TEST -I"$JNI_INCLUDE" "$g/jni.c" "$r/tests/host-egl.c" "$s/tests/present-egl.c" "$out/ro.a" "${libs[@]}" -o "$out/libscene3preview.so"
 python3 "$s/tests/extend-tests.py" "$out/java-ro" scene3preview
 rm "$out/java-ro/CombinedSceneIsolationTest.java"
 "$JAVAC" -d "$out/classes" "$out/java-ro/"*.java
 for n in Scene3DHostTest Scene3DIndependent Scene3DPresentHostTest;do java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" "io.opencore.voxelpreview.$n";done
 ;;
editable)
 e="$ne/multi-y-editable-jni"
 "$RUSTC" "${flags[@]}" --cfg scene_edit_jni_test --crate-name editable_scene3d "$g/lib.rs" -o "$out/ed.a"
 cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -DEDIT3_HOST_TEST -I"$JNI_INCLUDE" "$e/native/jni.c" "$e/tests/egl.c" "$out/ed.a" "${libs[@]}" -o "$out/libeditable3d.so"
 "$JAVAC" -d "$out/classes" "$e/tests/android/content/Context.java" "$e/tests/io/opencore/voxelpreview/"*.java
 for n in Editable3DHostTest IndependentProfiles;do java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" "io.opencore.voxelpreview.$n" "$(mktemp -d "$out/fixture.XXXXXXXX")";done
 ;;
finite)
 e="$ne/multi-y-finite-jni"
 "$RUSTC" "${flags[@]}" --cfg scene_edit_jni_test --crate-name finite_scene3d "$g/lib.rs" -o "$out/fi.a"
 cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -DEDIT3_HOST_TEST -I"$JNI_INCLUDE" -I"$JNI_INCLUDE/linux" "$g/jni.c" "$g/tests/egl.c" "$out/fi.a" "${libs[@]}" -o "$out/libfinite3d.so"
 "$JAVAC" -d "$out/classes" "$g/tests/Context.java" "$g/tests/FiniteScene3DPreview.java" "$g/tests/FiniteScene3DHostEgl.java" "$e/tests/io/opencore/voxelpreview/Finite3DHostTest.java" "$e/tests/io/opencore/voxelpreview/ReviewerFiniteProfiles.java"
 for n in Finite3DHostTest ReviewerFiniteProfiles;do java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" "io.opencore.voxelpreview.$n" "$(mktemp -d "$out/fixture.XXXXXXXX")";done
 ;;
*)exit 1;;
esac
