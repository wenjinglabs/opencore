#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")"&&pwd)
[[ $# == 3 ]]||{ echo 'usage: run-host.sh VERIFIED_HOST_OUT EXACT_DSO_SHA NEW_OUT' >&2;exit 2; }
host=$(realpath "$1");out="$3"; [[ ! -e "$out" ]]||exit 2
[[ "$2" =~ ^[0-9a-f]{64}$ && "$(sha256sum "$host/libvoxelpreview.so"|cut -d' ' -f1)" == "$2" ]]||exit 2
mkdir -p "$out/classes";out=$(realpath "$out");probe="$here/../original-scene-present-lifecycle-qa"
(
 cd "$probe";sha256sum -c - <<'PINS'
8598561e2e7faa6e0d8bde1113b653d98b31ed6f8523141e71a7802d1af4f649  surface-probe.c
cb80b1bdee8c0e6544f388f11615e2a7f27f6169b26a8ee2f965f3b9cf3cd897  src/io/opencore/voxelpreview/SurfaceProbe.java
PINS
)
python3 -B "$here/prepare.py" "$out/generated"
cc -shared -fPIC -O2 -Wall -Wextra -I"$host/include" "$probe/surface-probe.c" -Wl,-l:libEGL.so.1 -o "$out/libscene_surface_qa.so"
java -m jdk.compiler/com.sun.tools.javac.Main -cp "$host/classes" -d "$out/classes" "$out/generated"/*.java "$probe/src/io/opencore/voxelpreview/SurfaceProbe.java"
sha256sum "$host/libvoxelpreview.so" "$out/libscene_surface_qa.so" "$out/generated"/*.java |awk '{n=$2;sub(/^.*\//,"",n);print $1,n}' > "$out/inputs.sha256"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true timeout 180 \
 java -Xcheck:jni -Djava.library.path="$host:$out" -cp "$out/classes:$host/classes" io.opencore.voxelpreview.OwnerDiagnosticsHostTest > "$out/report.jsonl" 2> "$out/host.log"
