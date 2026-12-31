#!/usr/bin/env bash
# Source-only proof: exact existing voxel + readonly Android JNI and new
# editable durable JNI into one single DSO. Production scripts unchanged.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}" "${NDK_LLVM:?verified NDK llvm}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
source_root="$(cd "$here/../.." && pwd)"
old="$(cd "$here/../voxel-opt/native" && pwd)";ro="$old/../../streaming-android-preview/native";edit="$old/../../streaming-editable-android/native"
python3 "$edit/generate.py";python3 "$here/combined-exports.py" "$out/exports.map"
remap=("--remap-path-prefix=$source_root=/OpenCore" "--remap-path-prefix=$out=/OpenCoreBuild")
base=("${remap[@]}" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 --target aarch64-linux-android)
"$RUSTC" "${base[@]}" --crate-name typed_core_safe --crate-type rlib "$old/typed_core_safe.rs" -o "$out/libtyped_core_safe.rlib"
"$RUSTC" "${base[@]}" --extern "typed_core_safe=$out/libtyped_core_safe.rlib" -L "dependency=$out" --crate-name voxelpreview --crate-type staticlib "$old/lib.rs" -o "$out/libvoxelpreview.a"
"$RUSTC" "${base[@]}" -Coverflow-checks=yes -Awarnings --crate-name streaming_preview --crate-type staticlib "$ro/lib.rs" -o "$out/libstreaming_preview.a"
"$RUSTC" "${base[@]}" -Coverflow-checks=yes -Awarnings --crate-name editable_streaming --crate-type staticlib "$edit/lib.rs" -o "$out/libeditable_streaming.a"
"$NDK_LLVM/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fPIC -O2 -shared "-ffile-prefix-map=$source_root=/OpenCore" "-ffile-prefix-map=$out=/OpenCoreBuild" "$old/jni.c" "$ro/jni.c" "$edit/jni.c" "$out/libvoxelpreview.a" "$out/libstreaming_preview.a" "$out/libeditable_streaming.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$out/exports.map" -o "$out/libvoxelpreview.so"
"$NDK_LLVM/llvm-strip" --strip-unneeded "$out/libvoxelpreview.so"
"$NDK_LLVM/llvm-readelf" -h -l -d --dyn-syms "$out/libvoxelpreview.so" > "$out/elf.txt"
"$NDK_LLVM/llvm-nm" --dynamic --defined-only "$out/libvoxelpreview.so" > "$out/exports.txt"
python3 - "$out" <<'PY'
import re,sys,pathlib,hashlib
p=pathlib.Path(sys.argv[1]);expected=set(re.findall(r'^\s*(Java_\w+);',(p/'exports.map').read_text(),re.M))
actual={line.split()[-1] for line in (p/'exports.txt').read_text().splitlines()}
assert actual==expected,(actual-expected,expected-actual)
elf=(p/'elf.txt').read_text();loads=re.findall(r'^\s+LOAD\s+.*',elf,re.M);assert len(loads)==4 and all(v.endswith('0x4000') for v in loads)
assert 'AArch64' in elf
b=(p/'libvoxelpreview.so').read_bytes();print(f'PASS one combined ARM64 API29 DSO exact exports={len(actual)} four16KiB, stripped bytes={len(b)} SHA256={hashlib.sha256(b).hexdigest()}')
PY
