#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../.."&&pwd)";: "${RUSTC:?verified rustc}" "${NDK:?verified NDK}"
[[ $# == 3 ]]||{ echo 'usage: build-arm.sh FINAL_CORE_EXTRACT/source EXACT_POSTPACK_ARM OLD_OUTPUT' >&2;exit 2;}
src="$(realpath "$1")";old="$(realpath "$2")";out="$(realpath -m "$3")"
[[ ! -e "$out" && "$out" != "$repo/"* ]];mkdir -m700 "$out"
ne="$src/native-evaluation";native="$ne/voxel-opt/native"
for k in libvoxelpreview.a libstreaming_preview.a libeditable_streaming.a libscene3_preview.a;do
 hash=$(awk -v n="separate/$k" '$2==n{print $1}' "$repo/native-evaluation/voxel-opt/release-025-native-preparation/results/arm-artifacts.sha256")
 [[ -n "$hash" && "$(sha256sum "$old/$k"|cut -d' ' -f1)" == "$hash" ]]
done
python3 -B "$h/prepare.py" "$src" "$out/route" candidate
d="$out/route/d224/generated";f="$out/route/f256/generated";ro="$out/readonly"
python3 -B "$ne/original-scene-present-jni-3d/prepare.py" "$ro"
base=("--remap-path-prefix=$src=/OpenCore" "--remap-path-prefix=$out=/OpenCoreMeshNeighborStudy" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android)
"$RUSTC" "${base[@]}" "--remap-path-prefix=$d=/OpenCoreEdit3" --crate-name editable_scene3d --crate-type staticlib "$d/lib.rs" -o "$out/libeditable_scene3d.a"
"$RUSTC" "${base[@]}" "--remap-path-prefix=$f=/OpenCoreFinite3" --crate-name finite_scene3d --crate-type staticlib "$f/lib.rs" -o "$out/libfinite_scene3d.a"
llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
"$llvm/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fPIC -O2 -shared "-ffile-prefix-map=$src=/OpenCore" "-ffile-prefix-map=$out=/OpenCoreMeshNeighborStudy" \
 "$native/jni.c" "$ne/streaming-android-preview/native/jni.c" "$ne/streaming-editable-android/native/jni.c" "-ffile-prefix-map=$ro=/OpenCoreScene3" "$ro/jni.c" "$ne/multi-y-editable-jni/native/jni.c" "-ffile-prefix-map=$f=/OpenCoreFinite3" "$f/jni.c" \
 "$old/libvoxelpreview.a" "$old/libstreaming_preview.a" "$old/libeditable_streaming.a" "$old/libscene3_preview.a" "$out/libeditable_scene3d.a" "$out/libfinite_scene3d.a" \
 -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$native/exports.map" -o "$out/libvoxelpreview.so"
"$llvm/llvm-strip" --strip-unneeded "$out/libvoxelpreview.so"
"$llvm/llvm-readelf" -h -l -d --dyn-syms "$out/libvoxelpreview.so" > "$out/elf.txt"
"$llvm/llvm-nm" --dynamic --defined-only "$out/libvoxelpreview.so" > "$out/exports.txt"
python3 - "$out" "$repo/native-evaluation/voxel-opt/release-025-native-preparation/results/exports126.txt" <<'PY'
import sys,re,hashlib
from pathlib import Path
p=Path(sys.argv[1]);a=set(Path(sys.argv[2]).read_text().splitlines());b={l.split()[-1]for l in (p/'exports.txt').read_text().splitlines()};assert a==b and len(a)==126
t=(p/'elf.txt').read_text();loads=[l.split()for l in t.splitlines()if re.match(r'^\s+LOAD\s+',l)]
assert 'ELF64'in t and 'AArch64'in t and len(loads)==4
for l in loads:
 f=''.join(l[6:-1]);assert l[-1]=='0x4000'and not ('W'in f and 'E'in f)
stack=[l.split()for l in t.splitlines()if re.match(r'^\s+GNU_STACK\s+',l)];assert len(stack)==1 and ''.join(stack[0][6:-1])=='RW'
assert not any(x in t for x in ('TEXTREL','(RPATH)','(RUNPATH)'))
assert set(re.findall(r'Shared library: \[([^]]+)\]',t))=={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'}
b=(p/'libvoxelpreview.so').read_bytes();print('PASS actual isolated ARM64 API29 candidate',len(b),hashlib.sha256(b).hexdigest(),'exact126/4x16KiB/true dependencies')
PY
