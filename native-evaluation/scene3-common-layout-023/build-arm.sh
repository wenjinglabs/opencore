#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified Rust}" "${NDK_LLVM:?verified NDK}"
if [[ $# != 2 ]];then echo 'usage: build-arm.sh EXACT_023_STAGE OUT' >&2;exit 2;fi
stage="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
prior="$h/../scene3-common-023"
(cd "$stage" && sha256sum -c "$prior/results/prior-artifacts.sha256" >/dev/null)
(cd "$stage/B-source" && sha256sum -c "$prior/results/prior-native-source.sha256" >/dev/null)
[ "$(find "$stage/B-source/native-evaluation" -type f | wc -l)" = 272 ]
# Use the same three already verified old archives in each comparison.
# Prior common study rebuilt / byte-proved them from full/closed input.
# Here isolate only the two-field-layout changes, generating from full A
# and closed B independently; both links use exact old canonical bytes.
for mode in A B;do
 if [[ "$mode" = A ]];then src="$stage";else src="$stage/B-source";fi
 dest="$out/$mode";mkdir "$dest"
 python3 "$h/prepare.py" "$src" "$dest/scene"
 ro="$dest/scene/readonly";native="$src/native-evaluation/voxel-opt/native"
 streaming="$native/../../streaming-android-preview/native";editable="$native/../../streaming-editable-android/native";edit3="$native/../../multi-y-editable-jni"
 remap=("--remap-path-prefix=$src=/OpenCore" "--remap-path-prefix=$dest=/OpenCoreBuild")
 flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 --target aarch64-linux-android -Coverflow-checks=yes -Awarnings)
 for v in shared compact;do
   # Baseline shared archive once is sufficient; prior exact A/B checked.
   if [[ "$v" = shared && "$mode" = B ]];then continue;fi
   gen="$dest/scene/$v"; mkdir "$dest/$v"
   "$RUSTC" "${remap[@]}" "--remap-path-prefix=$gen=/OpenCoreCommon3" "${flags[@]}" --crate-name scene3_common --crate-type staticlib "$gen/lib.rs" -o "$dest/$v/libscene3_common.a"
   "$NDK_LLVM/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fPIC -O2 -shared "-ffile-prefix-map=$src=/OpenCore" "-ffile-prefix-map=$dest=/OpenCoreBuild" "$native/jni.c" "$streaming/jni.c" "$editable/jni.c" "-ffile-prefix-map=$ro=/OpenCoreScene3" "$ro/jni.c" "$edit3/native/jni.c" "$stage/arm/libvoxelpreview.a" "$stage/arm/libstreaming_preview.a" "$stage/arm/libeditable_streaming.a" "$dest/$v/libscene3_common.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$native/exports.map" -o "$dest/$v/libvoxelpreview.so"
   "$NDK_LLVM/llvm-strip" --strip-unneeded "$dest/$v/libvoxelpreview.so"
   "$NDK_LLVM/llvm-readelf" -h -l -d --dyn-syms "$dest/$v/libvoxelpreview.so" >"$dest/$v/elf.txt"
   "$NDK_LLVM/llvm-nm" --dynamic --defined-only "$dest/$v/libvoxelpreview.so" >"$dest/$v/exports.txt"
 done
done
cmp "$out/A/compact/libscene3_common.a" "$out/B/compact/libscene3_common.a"
python3 - "$stage" "$out" <<'PY'
import sys,re,hashlib
from pathlib import Path
stage,p=map(Path,sys.argv[1:]);expected=set(re.findall(r'\b(Java_\w+);',(stage/'native-evaluation/voxel-opt/native/exports.map').read_text()))
assert len(expected)==100
canonical=(stage/'arm/libvoxelpreview.so').read_bytes();s=(p/'A/shared/libvoxelpreview.so').read_bytes();a=(p/'A/compact/libvoxelpreview.so').read_bytes();b=(p/'B/compact/libvoxelpreview.so').read_bytes()
def h(x):return hashlib.sha256(x).hexdigest()
assert h(s)=='04112e2e44763dd4e2c29098383122ffb7b2716e5a8d982895e178da5dc3a50a' and a==b
for mode in ['A/shared','A/compact','B/compact']:
 q=p/mode;actual={x.split()[-1]for x in(q/'exports.txt').read_text().splitlines()};elf=(q/'elf.txt').read_text()
 assert actual==expected and len(actual)==100
 loads=re.findall(r'^\s+LOAD\s+.*',elf,re.M);assert len(loads)==4 and all(x.endswith('0x4000')for x in loads)
 assert 'AArch64' in elf and 'TEXTREL' not in elf and re.search(r'GNU_STACK.*\bRW\b',elf)
 assert set(re.findall(r'Shared library: \[([^]]+)\]',elf))=={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'}
 assert not any('FiniteScene3D' in x for x in actual)
print('PASS exact A/B optional editor candidate',len(a),'B SHA256='+h(a),'common baseline',len(s),'difference',len(a)-len(s),'canonical',len(canonical),'same100 scoped JNI / 4x16KiB / six deps, no F256')
PY
