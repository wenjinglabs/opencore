#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust 1.97.0}"
: "${NDK:?verified NDK r27c}"
out="${1:-$root/build}"; mkdir -p "$out"; out="$(realpath "$out")"
# Canonical source/output paths for this preview's native Rust/C artifacts.
# In an extracted Core bundle the source directory has the same layout.
source_root="$(cd "$root/../../.." && pwd)"
remap=("--remap-path-prefix=$source_root=/OpenCore" "--remap-path-prefix=$out=/OpenCoreBuild")
# Direct Rust safe-core link. Excludes standalone staged transfer FFI.
"$RUSTC" "${remap[@]}" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 --target aarch64-linux-android --crate-name typed_core_safe --crate-type rlib "$root/typed_core_safe.rs" -o "$out/libtyped_core_safe.rlib"
"$RUSTC" "${remap[@]}" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 --target aarch64-linux-android --extern "typed_core_safe=$out/libtyped_core_safe.rlib" -L "dependency=$out" --crate-name voxelpreview --crate-type staticlib "$root/lib.rs" -o "$out/libvoxelpreview.a"
streaming="$root/../../streaming-android-preview/native"
# Same Rust toolchain/allocator/runtime, one final JNI DSO. Separate static
# archive isolates the signed original world controller and avoids namespace
# collisions with the existing packed/typed renderer source.
"$RUSTC" "${remap[@]}" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-name streaming_preview --crate-type staticlib "$streaming/lib.rs" -o "$out/libstreaming_preview.a"
editable="$root/../../streaming-editable-android/native"
# Exact durable original controller + store joined to existing single DSO.
# Mechanical source child attachment is checked against frozen hashes.
python3 "$editable/generate.py"
"$RUSTC" "${remap[@]}" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-name editable_streaming --crate-type staticlib "$editable/lib.rs" -o "$out/libeditable_streaming.a"
# Reviewed original 3D CPU scene + explicit EGL default-surface extension.
scene="$root/../../original-scene-present-jni-3d"
scene_tmp="$(mktemp -d "$out/scene3.XXXXXXXX")"
trap 'rm -rf "$scene_tmp"' EXIT
scene_gen="$scene_tmp/generated"
python3 "$scene/prepare.py" "$scene_gen"
"$RUSTC" "${remap[@]}" "--remap-path-prefix=$scene_gen=/OpenCoreScene3" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-name scene3_preview --crate-type staticlib "$scene_gen/lib.rs" -o "$out/libscene3_preview.a"
# Exact reviewed editable multi-Y SWD2 build closure. Generate separately
# within the existing scratch directory; use remapped paths for rebuild parity.
edit3="$root/../../multi-y-editable-jni"
edit3_gen="$scene_tmp/edit3-generated"
python3 "$edit3/prepare.py" "$edit3_gen"
"$RUSTC" "${remap[@]}" "--remap-path-prefix=$edit3_gen=/OpenCoreEdit3" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-name editable_scene3d --crate-type staticlib "$edit3_gen/lib.rs" -o "$out/libeditable_scene3d.a"
# Exact additive F256 standalone archive, control retains all old100 archives.
finite="$root/../../multi-y-finite-jni"
finite_root="$scene_tmp/finite";mkdir "$finite_root"
finite_gen="$finite_root/generated"
python3 "$finite/prepare.py" "$finite_gen"
"$RUSTC" "${remap[@]}" "--remap-path-prefix=$finite_gen=/OpenCoreFinite3" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-name finite_scene3d --crate-type staticlib "$finite_gen/lib.rs" -o "$out/libfinite_scene3d.a"
llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
"$llvm/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fPIC -O2 -shared "-ffile-prefix-map=$source_root=/OpenCore" "-ffile-prefix-map=$out=/OpenCoreBuild" "$root/jni.c" "$streaming/jni.c" "$editable/jni.c" "-ffile-prefix-map=$scene_gen=/OpenCoreScene3" "$scene_gen/jni.c" "$edit3/native/jni.c" "-ffile-prefix-map=$finite_gen=/OpenCoreFinite3" "$finite_gen/jni.c" "$out/libvoxelpreview.a" "$out/libstreaming_preview.a" "$out/libeditable_streaming.a" "$out/libscene3_preview.a" "$out/libeditable_scene3d.a" "$out/libfinite_scene3d.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$root/exports.map" -o "$out/libvoxelpreview.so"
"$llvm/llvm-strip" --strip-unneeded "$out/libvoxelpreview.so"
"$llvm/llvm-readelf" -h -l -d --dyn-syms "$out/libvoxelpreview.so" > "$out/elf.txt"
sha256sum "$out/libvoxelpreview.so"
