#!/usr/bin/env bash
# Host only: exact original flags and same source tree. A baseline, P
# instrumented, B profile-use. No production files, no actual ARM profile.
set -euo pipefail
h=$(cd "$(dirname "$0")"&&pwd);repo=$(cd "$h/../.."&&pwd);qa="$repo/native-evaluation";p="$qa/scene3-transient-upload-study";: "${RUSTC:?verified Rust1.97 compiler}"
[[ $# == 4 && ( "$3" == A || "$3" == P || "$3" == B ) ]]||{ echo 'usage: build.sh STABLE_PREP EXACT_025_HOST_PROOF A|P|B PROFILE_DIR_OR_FILE' >&2;exit 2;}
root=$(realpath "$1");old=$(realpath "$2");mode="$3";prof=$(realpath "$4");out="$root/$mode";[[ ! -e "$out" && "$root" != "$repo/"* ]];mkdir -m700 "$out"
[[ "$($RUSTC -vV|grep '^release: ')" == 'release: 1.97.0' && "$($RUSTC -vV|grep '^LLVM version: ')" == 'LLVM version: 22.1.6' ]]
(cd "$root";sha256sum -c generated.sha256 >/dev/null)
(cd "$old";sha256sum -c "$p/results/host-inputs.sha256" >/dev/null)
(cd "$repo";sha256sum -c "$qa/voxel-opt/release-025-native-preparation/results/host-test-source.sha256" >/dev/null)
ne="$root/source/native-evaluation";native="$ne/voxel-opt/native";stream="$ne/streaming-android-preview";edit="$ne/streaming-editable-android";ro="$root/generated/readonly/generated";d="$root/generated/d224/generated";f="$root/generated/f256/generated"
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0)
more=(-Coverflow-checks=yes -Awarnings)
case "$mode" in A) pg=();;P) [[ -d "$prof" ]];pg=("-Cprofile-generate=$prof");;B) [[ -f "$prof" && -s "$prof" ]];pg=("-Cprofile-use=$prof" -Cllvm-args=-pgo-warn-missing-function);;esac
# Exactly same baseline flags, crate names, compiler and generated sources.
# Only instrumentation/use flag changes. Missing-function flag reports
# LLVM PGO evidence; it does not change target-quality configuration.
run(){ local name="$1";shift;echo "compile $mode $name";"$RUSTC" "${flags[@]}" "${pg[@]}" --crate-name "$name" "$@" 2>"$out/$name.stderr";}
run typed_core_safe --crate-type rlib "$native/typed_core_safe.rs" -o "$out/libtyped_core_safe.rlib"
run voxelpreview --extern "typed_core_safe=$out/libtyped_core_safe.rlib" -L "dependency=$out" --crate-type staticlib "$native/lib.rs" -o "$out/libvoxelpreview.a"
run streaming_preview "${more[@]}" --crate-type staticlib "$stream/native/lib.rs" -o "$out/libstreaming_preview.a"
run editable_streaming "${more[@]}" --crate-type staticlib "$edit/native/lib.rs" -o "$out/libeditable_streaming.a"
run scene3_preview "${more[@]}" --cfg service_fault --crate-type staticlib "$ro/lib.rs" -o "$out/libscene3_preview.a"
run editable_scene3d "${more[@]}" --cfg scene_edit_jni_test --cfg service_fault --crate-type staticlib "$d/lib.rs" -o "$out/libeditable_scene3d.a"
run finite_scene3d "${more[@]}" --cfg scene_edit_jni_test --cfg service_fault --crate-type staticlib "$f/lib.rs" -o "$out/libfinite_scene3d.a"
"$h/relink.sh" "$root" "$old" "$mode"
