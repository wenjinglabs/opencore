#!/usr/bin/env bash
set -euo pipefail
: "${JAVAC:?verified javac}"
[[ $# == 1 ]] || { echo "usage: run.sh HOST_OUT" >&2;exit 2; }
root="$(cd "$(dirname "$0")" && pwd)";out="$(realpath "$1")"
ui="$root/../voxel-opt/streaming-editable-ui-android/src/io/opencore/voxelpreview"
[[ -f "$out/libvoxelpreview.so" && -f "$out/libeditableegl.so" && -d "$out/classes" ]]
"$JAVAC" -cp "$out/classes" -d "$out/classes" "$ui/EditableNativeContract.java" "$ui/EditableRoute.java" "$root/NativeContractProbe.java" "$root/RouteFaultProbe.java"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
java -Xcheck:jni -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.NativeContractProbe "$(mktemp -d "$out/dense-contract.XXXXXXXX")"
java -Xcheck:jni -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.RouteFaultProbe "$(mktemp -d "$out/route-contract.XXXXXXXX")"
