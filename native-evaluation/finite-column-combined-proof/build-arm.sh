#!/usr/bin/env bash
# Source-only combined .27 stable A / opt-in C native proof, no APK.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../.."&&pwd)"
: "${RUSTC:?verified Rust1.97}" "${NDK:?verified NDK r27c}"
[[ $# == 3 ]]||{ echo 'usage: build-arm.sh A|C EXACT_SELECTED_ARM_DIR FRESH_OUT';exit 2;}
arm="$1";[[ "$arm" == A||"$arm" == C ]]||exit 2
prior="$(realpath "$2")";out="$(realpath -m "$3")"; [[ ! -e "$out" ]]||exit 2;mkdir -p "$out"
src="$out/source";dest="$out/arm";mkdir "$dest"
python3 -B "$h/prepare.py" "$src"
r="$repo/native-evaluation/voxel-opt/release-025-native-preparation/results"
[[ "$(sha256sum "$r/arm-artifacts.sha256"|cut -d' ' -f1)" == ad77b12cc7dd1594094cd35673bc592fef6082b1de238bbfcd45882eca277f55 ]]
[[ "$(sha256sum "$prior/libvoxelpreview.so"|cut -d' ' -f1)" == 8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643 ]]
# Keep identical five original compiled archives. Copy and verify bytes, no
# recompilation/change of old static archives. F256 compiled fresh per arm.
old=(libvoxelpreview.a libstreaming_preview.a libeditable_streaming.a libscene3_preview.a libeditable_scene3d.a)
for f in "${old[@]}";do
 hash="$(awk -v n="separate/$f" '$2==n{print $1}' "$r/arm-artifacts.sha256")"
 [[ -n "$hash"&&"$(sha256sum "$prior/$f"|cut -d' ' -f1)" == "$hash" ]]
 cp "$prior/$f" "$dest/$f";cmp "$prior/$f" "$dest/$f"
done
ne="$src/native-evaluation";native="$ne/voxel-opt/native";streaming="$ne/streaming-android-preview/native";edit="$ne/streaming-editable-android/native";scene="$ne/original-scene-present-jni-3d";edit3="$ne/multi-y-editable-jni"
tmp="$(mktemp -d "$dest/scene3.XXXXXXXX")";ro="$tmp/generated"
python3 -B "$scene/prepare.py" "$ro"
f="$tmp/finite/generated";mkdir "$tmp/finite";python3 -B "$ne/finite-column-materialize/prepare.py" "$f" finite "$arm"
[[ "$(sha256sum "$f/generator_hash.rs"|cut -d' ' -f1)" == f2aed59fbca42a512b2d8ed305a694bc9b8fade84433dbcd255ff1b7461a32e5 ]]
if [[ "$arm" == A ]];then
 [[ "$(sha256sum "$f/generator.rs"|cut -d' ' -f1)" == 6d3baedf42c57670e05329ed53ca355aad9e66a1a9148567edb73b913b5eb2a3 ]]
 [[ "$(sha256sum "$f/original.rs"|cut -d' ' -f1)" == 5aa9038b12923d25c268cc1a807bce4ee6bbc3727b5efd98b3f71c6c72ad6fd3 ]]
else
 [[ "$(sha256sum "$f/generator.rs"|cut -d' ' -f1)" == 2fbc8893a1040fbdbc896b6cc12ba498aaf46f71a960dff63e46a6b907ebe224 ]]
 [[ "$(sha256sum "$f/original.rs"|cut -d' ' -f1)" == a39f8efa0f6f7a4c520a9164b4739e4396c7f26384476c013073c8ed9d3ff5e9 ]]
fi
remap=("--remap-path-prefix=$src=/OpenCore" "--remap-path-prefix=$dest=/OpenCoreBuild" "--remap-path-prefix=$f=/OpenCoreFinite3")
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-type staticlib)
"$RUSTC" "${remap[@]}" "${flags[@]}" --crate-name finite_scene3d "$f/lib.rs" -o "$dest/libfinite_scene3d.a"
if [[ "$arm" == A ]];then cmp "$dest/libfinite_scene3d.a" "$prior/libfinite_scene3d.a";fi
llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
"$llvm/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fPIC -O2 -shared "-ffile-prefix-map=$src=/OpenCore" "-ffile-prefix-map=$dest=/OpenCoreBuild" "$native/jni.c" "$streaming/jni.c" "$edit/jni.c" "-ffile-prefix-map=$ro=/OpenCoreScene3" "$ro/jni.c" "$edit3/native/jni.c" "-ffile-prefix-map=$f=/OpenCoreFinite3" "$f/jni.c" "$dest/libvoxelpreview.a" "$dest/libstreaming_preview.a" "$dest/libeditable_streaming.a" "$dest/libscene3_preview.a" "$dest/libeditable_scene3d.a" "$dest/libfinite_scene3d.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$native/exports.map" -o "$dest/libvoxelpreview.so"
"$llvm/llvm-strip" --strip-unneeded "$dest/libvoxelpreview.so"
if [[ "$arm" == A ]];then cmp "$dest/libvoxelpreview.so" "$prior/libvoxelpreview.so";fi
"$llvm/llvm-readelf" -h -l -d --dyn-syms "$dest/libvoxelpreview.so" >"$dest/elf.txt"
"$llvm/llvm-nm" --dynamic --defined-only "$dest/libvoxelpreview.so" >"$dest/exports.txt"
python3 - "$dest" "$r/exports126.txt" <<'PY'
from pathlib import Path
import re,sys,hashlib
d,e=map(Path,sys.argv[1:]);assert hashlib.sha256(e.read_bytes()).hexdigest()=='5ce0482733ebdade87138e06a2cadc5814b3efe8ac39da990de0b16280f6ea0c'
actual={x.split()[-1] for x in (d/'exports.txt').read_text().splitlines()}
assert actual==set(e.read_text().splitlines())and len(actual)==126
s=(d/'elf.txt').read_text();loads=re.findall(r'^\s+LOAD\s+.*',s,re.M)
assert 'AArch64'in s and len(loads)==4 and all(x.endswith('0x4000')for x in loads)
assert re.search(r'^\s+GNU_STACK\s+.*\bRW\b',s,re.M) and 'TEXTREL'not in s
assert re.findall(r'Shared library: \[(.*?)\]',s)==['libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so']
assert all(n in s for n in ('eglSwapBuffers','glBlitFramebuffer','fsync','openat','flock','renameat','syscall'))
p=d/'libvoxelpreview.so';print(f'PASS normal combined ARM126 exact previous old100+finite26/4x16KiB/NX/six dependencies {p.stat().st_size} bytes SHA256={hashlib.sha256(p.read_bytes()).hexdigest()}')
PY
# Generated tree preserved in isolated scratch for independent comparison.
(cd "$src";sha256sum -c source-closure.sha256 >/dev/null;sha256sum -c aux-proof.sha256 >/dev/null)
(cd "$dest";sha256sum "${old[@]}" libfinite_scene3d.a libvoxelpreview.so >artifacts.sha256;cat artifacts.sha256)
echo "$f" >"$out/generated-pointer"
echo "$ro" >"$out/readonly-pointer"
