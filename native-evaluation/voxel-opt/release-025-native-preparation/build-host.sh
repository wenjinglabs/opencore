#!/usr/bin/env bash
# Actual restored old100 + both .25 126-JNI host variants. Test helpers only.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../../.."&&pwd)";qa="$repo/native-evaluation"
: "${RUSTC:?verified Rust1.97}" "${NDK:?verified NDK r27c}" "${JAVAC:?verified javac}"
[[ $# == 2 ]] || { echo 'usage: build-host.sh EXACT_024_CORE_EXTRACT OUT' >&2;exit 2; }
core="$(realpath "$1")";out="$(realpath -m "$2")";mkdir -p "$out"
[[ -z "$(ls -A "$out")" ]] || { echo 'empty scratch required' >&2;exit 2; }
case "$out/" in "$repo/"*)echo 'scratch external only';exit 2;;esac
(cd "$repo";sha256sum -c "$h/results/host-test-source.sha256" >/dev/null)
python3 -B "$h/prepare.py" "$core/source" "$out/source" common
cmp "$out/source/source-closure.sha256" "$h/results/common-source-331.sha256"
src="$out/source/native-evaluation";root="$src/voxel-opt";native="$root/native"
stream="$src/streaming-android-preview";edit="$src/streaming-editable-android";scene="$src/original-scene-present-jni-3d";edit3="$src/multi-y-editable-jni";finite="$src/multi-y-finite-jni"
mkdir -p "$out/old100/include" "$out/old100/classes" "$out/separate" "$out/common" "$out/generated"
old="$out/old100";classes="$old/classes"
cp "$NDK/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/include/jni.h" "$old/include/"
[[ "$(sha256sum "$old/include/jni.h"|cut -d' ' -f1)" == 5df9074457c041b372f2c68ff646d6e8600cd673a223885e8df21c44c94ec667 ]]
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0)
more=(-Coverflow-checks=yes -Awarnings)
# Original old host compiler flags exactly preserve production and host-only
# faults; recorded binary hashes not promised across scratch paths.
"$RUSTC" "${flags[@]}" --crate-name typed_core_safe --crate-type rlib "$native/typed_core_safe.rs" -o "$old/libtyped_core_safe.rlib"
link=(--extern "typed_core_safe=$old/libtyped_core_safe.rlib" -L "dependency=$old")
"$RUSTC" "${flags[@]}" "${link[@]}" --crate-name voxelpreview --crate-type staticlib "$native/lib.rs" -o "$old/libvoxelpreview.a"
"$RUSTC" "${flags[@]}" "${more[@]}" --crate-name streaming_preview --crate-type staticlib "$stream/native/lib.rs" -o "$old/libstreaming_preview.a"
python3 -B "$edit/native/generate.py"
"$RUSTC" "${flags[@]}" "${more[@]}" --crate-name editable_streaming --crate-type staticlib "$edit/native/lib.rs" -o "$old/libeditable_streaming.a"
ro="$out/generated/readonly";python3 -B "$scene/prepare.py" "$ro"
"$RUSTC" "${flags[@]}" "${more[@]}" --cfg service_fault --crate-name scene3_preview --crate-type staticlib "$ro/lib.rs" -o "$old/libscene3_preview.a"
# Exact common generator creates separate D224/F256 sources and verifies common.
python3 -B "$finite/prepare-shared.py" "$out/generated/finite-common"
gen="$out/generated/finite-common";n="$gen/finite";d="$gen/d224/generated";s="$gen/shared"
"$RUSTC" "${flags[@]}" "${more[@]}" --cfg scene_edit_jni_test --cfg service_fault --crate-name editable_scene3d --crate-type staticlib "$d/lib.rs" -o "$old/libeditable_scene3d.a"
python3 -B "$qa/original-scene-present-jni-3d/tests/host-map.py" "$core/source/native-evaluation/voxel-opt/native/exports.map" "$old/scene3-host.map"
base_c=("$native/jni.c" "$stream/native/jni.c" "$edit/native/jni.c" "$ro/jni.c" "$qa/original-scene-jni-3d/tests/host-egl.c" "$qa/original-scene-present-jni-3d/tests/present-egl.c" "$edit3/native/jni.c" "$edit3/tests/egl.c")
base_a=("$old/libvoxelpreview.a" "$old/libstreaming_preview.a" "$old/libeditable_streaming.a" "$old/libscene3_preview.a")
ccflags=(-Wall -Wextra -Werror -O2 -fPIC -shared -DSCENE_HOST_TEST -DEDIT3_HOST_TEST -I "$old/include")
ld=(-l:libGLESv2.so.2 -l:libEGL.so.1 -ldl -lm -lpthread)
cc "${ccflags[@]}" "${base_c[@]}" "${base_a[@]}" "$old/libeditable_scene3d.a" "${ld[@]}" "-Wl,--no-undefined,--gc-sections,--version-script=$old/scene3-host.map" -o "$old/libvoxelpreview.so"
# Exact old100 symbols + 21 host-only helpers.
python3 - "$old/scene3-host.map" "$old/libvoxelpreview.so" <<'PY'
import re,sys,subprocess
from pathlib import Path
expected=set(re.findall(r'\b(Java_\w+);',Path(sys.argv[1]).read_text()))
actual={x.split()[-1] for x in subprocess.check_output(['nm','-D','--defined-only',sys.argv[2]],text=True).splitlines()}
assert expected==actual and len(actual)==121 and all('FiniteScene3D' not in x for x in actual)
PY
cc -Wall -Wextra -Werror -O2 -fPIC -shared -I "$old/include" "$qa/voxel-opt/typed-inspector-qa/host-egl.c" "$qa/streaming-android-preview/tests/host-egl.c" -l:libEGL.so.1 -l:libGLESv2.so.2 -Wl,--no-undefined -o "$old/libhostegl.so"
cc -Wall -Wextra -Werror -O2 -fPIC -shared -I "$old/include" "$qa/streaming-editable-android/tests/host-egl.c" -l:libEGL.so.1 -l:libGLESv2.so.2 -Wl,--no-undefined -o "$old/libeditableegl.so"
"$JAVAC" -encoding UTF-8 -d "$classes" "$qa/voxel-opt/typed-inspector-qa/java/io/opencore/voxelpreview/"*.java
mkdir "$out/streaming-java"
sed 's/System.loadLibrary("streamingpreview")/System.loadLibrary("voxelpreview")/' "$qa/streaming-android-preview/tests/io/opencore/voxelpreview/StreamingPreviewActivity.java" > "$out/streaming-java/StreamingPreviewActivity.java"
sed 's/System.loadLibrary("streamingpreview")/System.loadLibrary("hostegl")/' "$qa/streaming-android-preview/tests/io/opencore/voxelpreview/StreamingHostEgl.java" > "$out/streaming-java/StreamingHostEgl.java"
cp "$qa/streaming-android-preview/tests/io/opencore/voxelpreview/StreamingHostTest.java" "$out/streaming-java/"
"$JAVAC" -encoding UTF-8 -cp "$classes" -d "$classes" "$out/streaming-java/"*.java
"$JAVAC" -encoding UTF-8 -cp "$classes" -d "$classes" "$qa/streaming-editable-android/tests/android/content/Context.java" "$qa/streaming-editable-android/tests/io/opencore/voxelpreview/"*.java "$qa/streaming-editable-android/tests/combined/CombinedEditableIsolationTest.java"
python3 -B "$qa/original-scene-present-jni-3d/tests/extend-tests.py" "$out/scene3-java" voxelpreview
"$JAVAC" -encoding UTF-8 -cp "$classes" -d "$classes" "$out/scene3-java/"*.java
mkdir "$out/edit3-java"
for f in "$edit3/tests/io/opencore/voxelpreview/"*.java;do sed 's/System.loadLibrary("editable3d")/System.loadLibrary("voxelpreview")/' "$f" > "$out/edit3-java/$(basename "$f")";done
"$JAVAC" -encoding UTF-8 -cp "$classes" -d "$classes" "$out/edit3-java/"*.java "$edit3/tests/combined/CombinedEditable3DIsolationTest.java" "$qa/scene3-common-023/tests/SameJvmScene3Common.java" "$qa/voxel-opt/finite-qa/FiniteDemoGameTest.java"
sha256sum "$old"/libvoxelpreview.so "$old"/libhostegl.so "$old"/libeditableegl.so > "$out/old100-host.sha256"
touch "$out/old100-ready"
echo 'PASS actual restored old100 host121 JNI/helpers and legacy classes ready'
# Build new separate and common52 control under the same old4 archives.
"$RUSTC" "${flags[@]}" "${more[@]}" --cfg scene_edit_jni_test --cfg service_fault --crate-name finite_scene3d --crate-type staticlib "$n/lib.rs" -o "$out/separate/libfinite_scene3d.a"
"$RUSTC" "${flags[@]}" "${more[@]}" --cfg scene_edit_jni_test --cfg service_fault --crate-name editable_finite_scene3d --crate-type staticlib "$s/lib.rs" -o "$out/common/libeditable_finite_scene3d.a"
python3 - "$old/scene3-host.map" "$src/voxel-opt/native/exports.map" "$n" "$out" <<'PY'
import re,sys
from pathlib import Path
old,prod,n,out=map(Path,sys.argv[1:])
s=old.read_text();o=set(re.findall(r'\b(Java_\w+);',s));new=set(re.findall(r'\b(Java_\w+);',prod.read_text()))
names=sorted(new-o);assert len(names)==26 and all('_FiniteScene3DPreview_' in x for x in names)
helpers=[]
for path,pat in [(n/'jni.c','T'),(n/'tests/egl.c','J')]:
 helpers+=['Java_io_opencore_voxelpreview_FiniteScene3DHostEgl_'+x for x in re.findall(r'JNIEXPORT\s+\w+\s+JNICALL\s+'+pat+r'\((\w+)\)',path.read_text())]
assert len(helpers)==len(set(helpers))==6
out.joinpath('full-host.map').write_text(s.replace(' local: *;',''.join('  '+x+';\n' for x in names+helpers)+' local: *;'))
PY
for mode in separate common;do
 if [[ $mode == separate ]];then a=("$old/libeditable_scene3d.a" "$out/separate/libfinite_scene3d.a");else a=("$out/common/libeditable_finite_scene3d.a");fi
 cc "${ccflags[@]}" "${base_c[@]}" "$n/jni.c" "$n/tests/egl.c" "${base_a[@]}" "${a[@]}" "${ld[@]}" "-Wl,--no-undefined,--gc-sections,--version-script=$out/full-host.map" -o "$out/$mode/libvoxelpreview.so"
done
python3 - "$out" <<'PY'
import re,sys,subprocess
from pathlib import Path
p=Path(sys.argv[1]);expected=set(re.findall(r'\b(Java_\w+);',(p/'full-host.map').read_text()))
assert len(expected)==153
for mode in ('separate','common'):
 actual={x.split()[-1] for x in subprocess.check_output(['nm','-D','--defined-only',str(p/mode/'libvoxelpreview.so')],text=True).splitlines()};assert actual==expected
 print(mode,'exact 126 JNI + 27 host-only helpers')
PY
mkdir "$out/finite-java"
for f in "$n/tests/FiniteScene3DPreview.java" "$n/tests/FiniteScene3DHostEgl.java" "$finite/tests/io/opencore/voxelpreview/"*.java;do sed 's/loadLibrary("finite3d")/loadLibrary("voxelpreview")/' "$f" > "$out/finite-java/$(basename "$f")";done
"$JAVAC" -encoding UTF-8 -cp "$classes" -d "$classes" "$out/finite-java/"*.java
"$RUSTC" "${flags[@]}" "${link[@]}" --test "$native/lib.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$old/core-tests"
"$RUSTC" "${flags[@]}" "${more[@]}" --test "$stream/native/lib.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$old/streaming-tests"
"$old/core-tests" --test-threads=1
"$old/streaming-tests" --test-threads=1
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
for mode in old100 separate common;do
 echo "===== actual host ${mode} ====="
 libs="$out/$mode:$old"
 j=(java -Xcheck:jni -ea "-Djava.library.path=$libs" -cp "$classes")
 for name in TypedSectionInspector TypedSectionViewerActivity CreativeMaterialTest TypedSlotGameTest StreamingHostTest;do "${j[@]}" "io.opencore.voxelpreview.$name";done
 "${j[@]}" io.opencore.voxelpreview.NativeModInspector "$qa/native-mod-manifest/samples/native-demo.nmod"
 "${j[@]}" io.opencore.voxelpreview.EditableHostTest phase1 "$(mktemp -d "$out/editable.XXXXXXXX")" 0
 for name in CombinedEditableIsolationTest Independent;do "${j[@]}" "io.opencore.voxelpreview.$name" "$(mktemp -d "$out/editable-qa.XXXXXXXX")";done
 finite_dir="$(mktemp -d "$out/finite-legacy.XXXXXXXX")"
 for phase in phase1 phase2;do "${j[@]}" io.opencore.voxelpreview.FiniteDemoGameTest "$phase" "$finite_dir";done
 "${j[@]}" io.opencore.voxelpreview.CombinedSceneIsolationTest "$(mktemp -d "$out/scene-isolation.XXXXXXXX")"
 "${j[@]}" io.opencore.voxelpreview.SameJvmScene3Common "$(mktemp -d "$out/combined-fixtures.XXXXXXXX")"
 if [[ $mode != old100 ]];then
  "${j[@]}" io.opencore.voxelpreview.SharedFiniteIsolationTest "$(mktemp -d "$out/finite-d224.XXXXXXXX")"
  "${j[@]}" io.opencore.voxelpreview.ReviewerFiniteProfiles "$(mktemp -d "$out/finite-profiles.XXXXXXXX")"
 fi
done
(cd "$out/source";sha256sum -c source-closure.sha256 >/dev/null)
sha256sum "$out"/{old100,separate,common}/libvoxelpreview.so
echo 'PASS full old100 and both combined exact126 host suites, actual Mesa/JDK only'
