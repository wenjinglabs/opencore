#!/usr/bin/env bash
# Optional independent separate fallback if common CPU/tail is not robust.
# Four legacy archives rebuilt independently by Common B from identical
# native source leaves (only staged builder and map differ); recompile the
# two isolated D224/F256 units and actual C relink from another fresh stage.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../../.."&&pwd)"
: "${RUSTC:?verified rustc}" "${NDK:?verified NDK}"
[[ $# == 3 ]] || { echo 'usage: build-separate-B.sh EXACT_024_CORE_EXTRACT ARM_PROOF OUT' >&2;exit 2; }
core="$(realpath "$1")";prior="$(realpath "$2")";out="$(realpath -m "$3")";mkdir -p "$out"
[[ -z "$(ls -A "$out")" ]] || { echo 'empty scratch only';exit 2; }
case "$out/" in "$repo/"*)echo 'external scratch only';exit 2;;esac
[[ "$(sha256sum "$prior/separate/libvoxelpreview.so"|cut -d' ' -f1)" == 8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643 ]]
src="$out/source";python3 -B "$h/prepare.py" "$core/source" "$src" separate
cmp "$src/source-closure.sha256" "$h/results/separate-source-331.sha256"
cmp "$prior/common-B-source/source-closure.sha256" "$h/results/common-source-331.sha256"
native="$src/native-evaluation/voxel-opt/native";streaming="$native/../../streaming-android-preview/native";edit="$native/../../streaming-editable-android/native";scene="$native/../../original-scene-present-jni-3d";edit3="$native/../../multi-y-editable-jni";finite="$native/../../multi-y-finite-jni"
dest="$out/arm";mkdir "$dest";tmp="$(mktemp -d "$dest/scene3.XXXXXXXX")";trap 'rm -rf "$tmp"' EXIT
ro="$tmp/generated";python3 -B "$scene/prepare.py" "$ro"
d="$tmp/edit3-generated";python3 -B "$edit3/prepare.py" "$d"
f="$tmp/finite/generated";mkdir "$tmp/finite";python3 -B "$finite/prepare.py" "$f"
remap=("--remap-path-prefix=$src=/OpenCore" "--remap-path-prefix=$dest=/OpenCoreBuild")
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-type staticlib)
"$RUSTC" "${remap[@]}" "--remap-path-prefix=$d=/OpenCoreEdit3" "${flags[@]}" --crate-name editable_scene3d "$d/lib.rs" -o "$dest/libeditable_scene3d.a"
"$RUSTC" "${remap[@]}" "--remap-path-prefix=$f=/OpenCoreFinite3" "${flags[@]}" --crate-name finite_scene3d "$f/lib.rs" -o "$dest/libfinite_scene3d.a"
cmp "$dest/libeditable_scene3d.a" "$prior/separate/libeditable_scene3d.a"
cmp "$dest/libfinite_scene3d.a" "$prior/separate/libfinite_scene3d.a"
# Actual independent archive creation is complete; separate finish uses
# verified bytes and fresh C wrappers. This also permits recovery from a
# relink/check failure without falsely rerunning the expensive Rust compiles.
bash "$h/finish-separate-B.sh" "$prior" "$out"
