#!/usr/bin/env bash
# Source-only .23 candidate; inputs are immutable stage + exact closed B.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified Rust}" "${NDK_LLVM:?verified NDK}"
if [[ $# != 2 ]];then echo 'usage: build-arm.sh EXACT_023_STAGE OUT' >&2;exit 2;fi
stage="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
(cd "$stage" && sha256sum -c "$h/results/prior-artifacts.sha256" >/dev/null)
[ "$(stat -c%s "$stage/arm/libvoxelpreview.so")" = 1456488 ]
[ "$(sha256sum "$stage/arm/libvoxelpreview.so"|cut -d' ' -f1)" = 8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1 ]
(cd "$stage/B-source" && sha256sum -c "$h/results/prior-native-source.sha256" >/dev/null)
[ "$(find "$stage/B-source/native-evaluation" -type f | wc -l)" = 272 ]
# Rebuild unchanged first three archives from the exact B closed tree, no
# touching original frozen stage. A uses the exact verified prior archives.
cp -a "$stage/B-source" "$out/B-source"
for mode in A B;do
 if [[ "$mode" = A ]];then src="$stage";else src="$out/B-source";fi
 dest="$out/$mode";mkdir "$dest"
 python3 "$h/prepare.py" "$src" "$dest/scene"
 gen="$dest/scene/shared";ro="$dest/scene/readonly";native="$src/native-evaluation/voxel-opt/native"
 # Match the canonical original build lexical entry paths too (rustc panic
 # location strings preserve ../ components even with prefix remapping).
 streaming="$native/../../streaming-android-preview/native";editable="$native/../../streaming-editable-android/native";edit3="$native/../../multi-y-editable-jni"
 remap=("--remap-path-prefix=$src=/OpenCore" "--remap-path-prefix=$dest=/OpenCoreBuild")
 flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 --target aarch64-linux-android)
 if [[ "$mode" = B ]];then
  "$RUSTC" "${remap[@]}" "${flags[@]}" --crate-name typed_core_safe --crate-type rlib "$native/typed_core_safe.rs" -o "$dest/libtyped_core_safe.rlib"
  "$RUSTC" "${remap[@]}" "${flags[@]}" --extern "typed_core_safe=$dest/libtyped_core_safe.rlib" -L "dependency=$dest" --crate-name voxelpreview --crate-type staticlib "$native/lib.rs" -o "$dest/libvoxelpreview.a"
  "$RUSTC" "${remap[@]}" "${flags[@]}" -Coverflow-checks=yes -Awarnings --crate-name streaming_preview --crate-type staticlib "$streaming/lib.rs" -o "$dest/libstreaming_preview.a"
  python3 "$editable/generate.py"
  "$RUSTC" "${remap[@]}" "${flags[@]}" -Coverflow-checks=yes -Awarnings --crate-name editable_streaming --crate-type staticlib "$editable/lib.rs" -o "$dest/libeditable_streaming.a"
  for f in libvoxelpreview.a libstreaming_preview.a libeditable_streaming.a;do cmp "$stage/arm/$f" "$dest/$f";done
  echo "PASS exact B rebuilt unchanged legacy archives match canonical A bytes"
  legacy="$dest"
 else legacy="$stage/arm";fi
 "$RUSTC" "${remap[@]}" "--remap-path-prefix=$gen=/OpenCoreCommon3" "${flags[@]}" -Coverflow-checks=yes -Awarnings --crate-name scene3_common --crate-type staticlib "$gen/lib.rs" -o "$dest/libscene3_common.a"
 "$NDK_LLVM/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fPIC -O2 -shared "-ffile-prefix-map=$src=/OpenCore" "-ffile-prefix-map=$dest=/OpenCoreBuild" "$native/jni.c" "$streaming/jni.c" "$editable/jni.c" "-ffile-prefix-map=$ro=/OpenCoreScene3" "$ro/jni.c" "$edit3/native/jni.c" "$legacy/libvoxelpreview.a" "$legacy/libstreaming_preview.a" "$legacy/libeditable_streaming.a" "$dest/libscene3_common.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$native/exports.map" -o "$dest/libvoxelpreview.so"
 "$NDK_LLVM/llvm-strip" --strip-unneeded "$dest/libvoxelpreview.so"
 "$NDK_LLVM/llvm-readelf" -h -l -d --dyn-syms "$dest/libvoxelpreview.so" >"$dest/elf.txt"
 "$NDK_LLVM/llvm-nm" --dynamic --defined-only "$dest/libvoxelpreview.so" >"$dest/exports.txt"
done
cmp "$out/A/libscene3_common.a" "$out/B/libscene3_common.a"
python3 - "$stage" "$out" <<'PY'
import sys,re,hashlib
from pathlib import Path
stage,p=map(Path,sys.argv[1:]);expected=set(re.findall(r'\b(Java_\w+);',(stage/'native-evaluation/voxel-opt/native/exports.map').read_text()))
assert len(expected)==100
canonical=(stage/'arm/libvoxelpreview.so').read_bytes();a=(p/'A/libvoxelpreview.so').read_bytes();b=(p/'B/libvoxelpreview.so').read_bytes()
assert a==b,'A/B common candidate native bytes differ'
for mode in ['A','B']:
 q=p/mode;actual={x.split()[-1]for x in(q/'exports.txt').read_text().splitlines()};elf=(q/'elf.txt').read_text()
 assert actual==expected and len(actual)==100
 loads=re.findall(r'^\s+LOAD\s+.*',elf,re.M);assert len(loads)==4 and all(x.endswith('0x4000')for x in loads)
 assert 'AArch64' in elf and 'TEXTREL' not in elf and re.search(r'GNU_STACK.*\bRW\b',elf)
 assert set(re.findall(r'Shared library: \[([^]]+)\]',elf))=={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'}
 assert not any('FiniteScene3D' in x for x in actual)
print('PASS exact A/B .23 source-only shared candidate',len(a),'B SHA256='+hashlib.sha256(a).hexdigest(), 'canonical',len(canonical),'difference',len(a)-len(canonical),'same100 scoped JNI / 4x16KiB / exact deps, no F256')
PY
