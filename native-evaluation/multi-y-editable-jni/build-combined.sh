#!/usr/bin/env bash
# Source-only coexistence proof, not a production patch or APK.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified rustc}" "${NDK_LLVM:?verified NDK}" "${JAVAC:?verified javac}" "${JNI_INCLUDE:?verified JNI}"
if [[ $# != 4 ]]; then echo 'usage: build-combined.sh EXACT_OLD_74_PROOF EXACT_NEW_ARM_OUT EXACT_NEW_HOST_OUT OUT' >&2;exit 2;fi
old="$(realpath "$1")";newarm="$(realpath "$2")";newhost="$(realpath "$3")";out="$4";mkdir -p "$out";out="$(realpath "$out")"
# Exact approved 74-JNI prior canonical artifact + actual old host test build.
python3 - "$old" "$newarm" <<'PY'
from pathlib import Path
import hashlib,sys
p,n=map(Path,sys.argv[1:]);d=(p/'A-out/libvoxelpreview.so').read_bytes();assert hashlib.sha256(d).hexdigest()=='f3a1284309e0b518e1166eb46c4c587d1c61d7557ab38ea5c2955a238553a4b7'
assert (p/'A-out/libscene3_preview.a').is_file() and (n/'libeditable_scene3d.a').is_file()
PY
(cd "$old" && sha256sum -c "$h/results/prior-artifacts.sha256")
# Exact prior scene bridge's reviewed generator. No old production source edits.
tmp="$(mktemp -d "$out/source.XXXXXXXX")";oldgen="$tmp/old";python3 "$h/../original-scene-present-jni-3d/prepare.py" "$oldgen"
v="$old/A/native-evaluation/voxel-opt/native";ro="$old/A/native-evaluation/streaming-android-preview";ed="$old/A/native-evaluation/streaming-editable-android"
oldscene="$h/../original-scene-jni-3d";oldpresent="$h/../original-scene-present-jni-3d"
python3 - "$old" "$h" "$out" <<'PY'
from pathlib import Path
import re,sys
old,h,o=map(Path,sys.argv[1:]);s=(old/'A/native-evaluation/voxel-opt/native/exports.map').read_text()
prefix='Java_io_opencore_voxelpreview_EditableScene3DPreview_';names=re.findall(r'\bJ\((nativeEditable3D\w+)\)',(h/'native/jni.c').read_text());assert len(set(names))==len(names)==26
assert len(re.findall(r'^\s*Java_\w+;',s,re.M))==74
(o/'exports.map').write_text(s.replace(' local: *;',''.join('  '+prefix+x+';\n'for x in names)+' local: *;'))
s=(old/'host-out/scene3-host.map').read_text()
helpers=[]
for f,p in [(h/'native/jni.c','T'),(h/'tests/egl.c','J')]:
 helpers += re.findall(r'JNIEXPORT\s+\w+\s+JNICALL\s+'+p+r'\((\w+)\)',f.read_text())
assert len(set(helpers))==len(helpers)==6
(o/'host.map').write_text(s.replace(' local: *;',''.join('  '+prefix+x+';\n'for x in names)+''.join('  Java_io_opencore_voxelpreview_EditableScene3DHostEgl_'+x+';\n'for x in helpers)+' local: *;'))
PY
a="$old/A-out"
"$NDK_LLVM/aarch64-linux-android29-clang" -Wall -Wextra -Werror -O2 -fPIC -shared "$v/jni.c" "$ro/native/jni.c" "$ed/native/jni.c" "$oldgen/jni.c" "$h/native/jni.c" "$a/libvoxelpreview.a" "$a/libstreaming_preview.a" "$a/libeditable_streaming.a" "$a/libscene3_preview.a" "$newarm/libeditable_scene3d.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$out/exports.map" -o "$out/libvoxelpreview-arm64.so"
"$NDK_LLVM/llvm-strip" --strip-unneeded "$out/libvoxelpreview-arm64.so"
"$NDK_LLVM/llvm-readelf" -h -l -d --dyn-syms "$out/libvoxelpreview-arm64.so" >"$out/elf.txt"
"$NDK_LLVM/llvm-nm" --dynamic --defined-only "$out/libvoxelpreview-arm64.so" >"$out/exports.txt"
python3 - "$old" "$out" <<'PY'
from pathlib import Path
import hashlib,re,sys
old,p=map(Path,sys.argv[1:]);a={x.split()[-1]for x in(p/'exports.txt').read_text().splitlines()};e=set(re.findall(r'\b(Java_\w+);',(p/'exports.map').read_text()));base=set(re.findall(r'\b(Java_\w+);',(old/'A/native-evaluation/voxel-opt/native/exports.map').read_text()))
assert len(base)==74 and len(a)==100 and a==e and base<a
elf=(p/'elf.txt').read_text();loads=re.findall(r'^\s+LOAD\s+.*',elf,re.M);assert len(loads)==4 and all(x.endswith('0x4000')for x in loads) and 'AArch64' in elf and 'TEXTREL' not in elf
b=(p/'libvoxelpreview-arm64.so').read_bytes();print(f'PASS one isolated combined ARM64 API29 DSO exact old74+new26={len(a)} exports, 4x16KiB, {len(b)}B SHA256={hashlib.sha256(b).hexdigest()}')
PY
a="$old/host-out"
cc -Wall -Wextra -Werror -O2 -fPIC -shared -DSCENE_HOST_TEST -DEDIT3_HOST_TEST -I"$JNI_INCLUDE" -I"$JNI_INCLUDE/linux" "$v/jni.c" "$ro/native/jni.c" "$ed/native/jni.c" "$oldgen/jni.c" "$oldscene/tests/host-egl.c" "$oldpresent/tests/present-egl.c" "$h/native/jni.c" "$h/tests/egl.c" "$a/libvoxelpreview.a" "$a/libstreaming_preview.a" "$a/libeditable_streaming.a" "$a/libscene3_preview.a" "$newhost/libeditable_scene3d.a" -l:libGLESv2.so.2 -l:libEGL.so.1 -ldl -lm -lpthread "-Wl,--no-undefined,--gc-sections,--version-script=$out/host.map" -o "$out/libvoxelpreview.so"
mkdir -p "$out/classes" "$out/java"
for f in "$h/tests/io/opencore/voxelpreview/"*.java;do sed 's/System.loadLibrary("editable3d")/System.loadLibrary("voxelpreview")/' "$f" >"$out/java/$(basename "$f")";done
"$JAVAC" -d "$out/classes" -cp "$a/classes" "$out/java/"*.java "$h/tests/combined/CombinedEditable3DIsolationTest.java"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
cp="$out/classes:$a/classes";libs="$out:$a"
# Old actual JNI surfaces use the same previous host fixtures/classes and
# the new single combined DSO; the old helper EGL libraries remain host-only.
for name in TypedSectionInspector TypedSectionViewerActivity CreativeMaterialTest TypedSlotGameTest StreamingHostTest;do java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" "io.opencore.voxelpreview.$name";done
java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" io.opencore.voxelpreview.NativeModInspector "$old/A/native-evaluation/native-mod-manifest/samples/native-demo.nmod"
java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" io.opencore.voxelpreview.EditableHostTest phase1 "$(mktemp -d "$out/old-edit.XXXXXXXX")" 0
for name in CombinedEditableIsolationTest Independent;do java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" "io.opencore.voxelpreview.$name" "$(mktemp -d "$out/old-isolation.XXXXXXXX")";done
for name in Scene3DHostTest Scene3DIndependent Scene3DPresentHostTest;do java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" "io.opencore.voxelpreview.$name";done
for name in Editable3DHostTest IndependentProfiles CombinedEditable3DIsolationTest;do java -Xcheck:jni -ea -Djava.library.path="$libs" -cp "$cp" "io.opencore.voxelpreview.$name" "$(mktemp -d "$out/fixture.XXXXXXXX")";done
