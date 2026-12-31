#!/usr/bin/env bash
set -euo pipefail
# Exact candidate host DSO/classes supplied by verified native build. No
# external task, no devices, no production source mutation.
here=$(cd "$(dirname "$0")" && pwd)
if [[ $# != 3 ]]; then echo 'usage: run-host.sh HOST_OUT EXPECTED_DSO_SHA256 NEW_OUT' >&2;exit 2;fi
host=$(realpath "$1");out="$3"; [[ ! -e "$out" ]] || { echo 'fresh output only' >&2;exit 2; }
[[ "$2" =~ ^[0-9a-f]{64}$ ]] || exit 2
actual=$(sha256sum "$host/libvoxelpreview.so"|cut -d' ' -f1); [[ "$actual" == "$2" ]] || { echo 'candidate DSO pin mismatch' >&2;exit 2; }
mkdir -p "$out/classes"
out=$(realpath "$out")
cc -shared -fPIC -O2 -Wall -Wextra -I"$host/include" "$here/surface-probe.c" -Wl,-l:libEGL.so.1 -o "$out/libscene_surface_qa.so"
java -m jdk.compiler/com.sun.tools.javac.Main -cp "$host/classes" -d "$out/classes" "$here"/src/io/opencore/voxelpreview/*.java
{
 sha256sum "$host/libvoxelpreview.so" "$host/include/jni.h" "$host/classes/io/opencore/voxelpreview/OriginalScene3DPreview.class" "$host/classes/io/opencore/voxelpreview/Scene3DPresentHostEgl.class" "$host/classes/io/opencore/voxelpreview/Scene3DHostEgl.class"|awk '{n=$2;sub(/^.*\//,"",n);print $1,n}'
 sha256sum "$out/libscene_surface_qa.so"|awk '{print $1,"libscene_surface_qa.so"}'
} > "$out/inputs.sha256"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true \
 timeout 240 java -Xcheck:jni -Djava.library.path="$host:$out" -cp "$out/classes:$host/classes" io.opencore.voxelpreview.PresentLifecycleQA > "$out/report.jsonl" 2> "$out/host.log"
