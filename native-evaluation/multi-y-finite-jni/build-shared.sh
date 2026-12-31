#!/usr/bin/env bash
# Isolated exact common module proof (52 JNI total, no 0.22 production edit).
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified rustc}" "${NDK_LLVM:?verified NDK}" "${JAVAC:?verified javac}" "${JNI_INCLUDE:?verified JNI}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
src="$out/source";python3 "$h/prepare-shared.py" "$src"
p="$h/../multi-y-editable-jni";n="$src/finite";o="$src/d224/generated";s="$src/shared"
f=(--edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-type staticlib)
"$RUSTC" "${f[@]}" --crate-name editable_scene3d "$o/lib.rs" -o "$out/old.a"
"$RUSTC" "${f[@]}" --crate-name finite_scene3d "$n/lib.rs" -o "$out/finite.a"
"$RUSTC" "${f[@]}" --crate-name shared_scene3d "$s/lib.rs" -o "$out/shared.a"
python3 - "$n" "$p" "$out" <<'PY'
from pathlib import Path
import re,sys
n,o,p=map(Path,sys.argv[1:])
old=re.findall(r'\bJ\((nativeEditable3D\w+)\)',(o/'native/jni.c').read_text());new=re.findall(r'\bJ\((nativeFinite3D\w+)\)',(n/'jni.c').read_text())
assert len(set(old))==len(old)==len(set(new))==len(new)==26
names=['Java_io_opencore_voxelpreview_EditableScene3DPreview_'+x for x in old]+['Java_io_opencore_voxelpreview_FiniteScene3DPreview_'+x for x in new]
p.joinpath('exports.map').write_text('{ global:\n'+''.join(' '+x+';\n'for x in names)+' local: *; };\n')
helpers=[]
for path,prefix,macro in [(o/'native/jni.c','EditableScene3DHostEgl','T'),(o/'tests/egl.c','EditableScene3DHostEgl','J'),(n/'jni.c','FiniteScene3DHostEgl','T'),(n/'tests/egl.c','FiniteScene3DHostEgl','J')]:
 helpers+=['Java_io_opencore_voxelpreview_'+prefix+'_'+m for m in re.findall(r'JNIEXPORT\s+\w+\s+JNICALL\s+'+macro+r'\((\w+)\)',path.read_text())]
assert len(set(helpers))==len(helpers)==12
p.joinpath('host.map').write_text('{ global:\n'+''.join(' '+x+';\n'for x in names+helpers)+' local: *; };\n')
PY
for mode in separate shared;do
 if [[ "$mode" == separate ]];then libs=("$out/old.a" "$out/finite.a");else libs=("$out/shared.a");fi
 "$NDK_LLVM/aarch64-linux-android29-clang" -Wall -Wextra -Werror -O2 -fPIC -shared "$p/native/jni.c" "$n/jni.c" "${libs[@]}" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$out/exports.map" -o "$out/lib${mode}52.so"
 "$NDK_LLVM/llvm-strip" --strip-unneeded "$out/lib${mode}52.so"
 "$NDK_LLVM/llvm-readelf" -h -l -d --dyn-syms "$out/lib${mode}52.so" >"$out/$mode.elf.txt"
 "$NDK_LLVM/llvm-nm" --dynamic --defined-only "$out/lib${mode}52.so" >"$out/$mode.exports.txt"
done
python3 - "$out" <<'PY'
import re,hashlib,sys
from pathlib import Path
p=Path(sys.argv[1]);e=set(re.findall(r'\b(Java_\w+);',(p/'exports.map').read_text()));sizes=[]
for mode in ['separate','shared']:
 a={x.split()[-1]for x in(p/(mode+'.exports.txt')).read_text().splitlines()};assert a==e and len(a)==52
 elf=(p/(mode+'.elf.txt')).read_text();loads=re.findall(r'^\s+LOAD\s+.*',elf,re.M);assert len(loads)==4 and all(x.endswith('0x4000')for x in loads)
 assert 'AArch64' in elf and 'TEXTREL' not in elf
 b=(p/('lib'+mode+'52.so')).read_bytes();sizes.append(len(b));print(mode,len(b),hashlib.sha256(b).hexdigest())
print(f'PASS exact same52 scoped JNI ABI, shared module DSO {sizes[1]}B vs separate archives {sizes[0]}B, difference {sizes[1]-sizes[0]}B; code size NOT process RSS')
PY
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg scene_edit_jni_test --cfg service_fault --crate-type staticlib --crate-name shared_scene3d "$s/lib.rs" -o "$out/shared-host.a"
cc -Wall -Wextra -Werror -O2 -fPIC -shared -DEDIT3_HOST_TEST -I"$JNI_INCLUDE" -I"$JNI_INCLUDE/linux" "$p/native/jni.c" "$p/tests/egl.c" "$n/jni.c" "$n/tests/egl.c" "$out/shared-host.a" -l:libGLESv2.so.2 -l:libEGL.so.1 -ldl -lm -lpthread "-Wl,--no-undefined,--gc-sections,--version-script=$out/host.map" -o "$out/libscene3shared.so"
mkdir -p "$out/classes" "$out/java"
for file in "$p/tests/io/opencore/voxelpreview/"*.java "$n/tests/FiniteScene3DPreview.java" "$n/tests/FiniteScene3DHostEgl.java" "$h/tests/io/opencore/voxelpreview/"*.java;do
 sed -e 's/loadLibrary("editable3d")/loadLibrary("scene3shared")/' -e 's/loadLibrary("finite3d")/loadLibrary("scene3shared")/' "$file" >"$out/java/$(basename "$file")"
done
"$JAVAC" -d "$out/classes" "$n/tests/Context.java" "$out/java/"*.java
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.SharedFiniteIsolationTest "$(mktemp -d "$out/shared-fixtures.XXXXXXXX")"
java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.IndependentProfiles "$(mktemp -d "$out/profiles.XXXXXXXX")"
java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.ReviewerFiniteProfiles "$(mktemp -d "$out/finite-profiles.XXXXXXXX")"
