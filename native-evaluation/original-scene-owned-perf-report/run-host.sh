#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
if [[ $# != 3 ]]; then echo 'usage: run-host.sh VERIFIED_HOST_OUT EXPECTED_DSO_SHA256 NEW_OUT' >&2;exit 2;fi
host=$(realpath "$1");out="$3"; [[ ! -e "$out" ]] || { echo 'fresh output only' >&2;exit 2; }
[[ "$2" =~ ^[0-9a-f]{64}$ ]]||exit 2
[[ "$(sha256sum "$host/libvoxelpreview.so"|cut -d' ' -f1)" == "$2" ]]||{ echo 'host DSO pin mismatch' >&2;exit 2; }
base="$here/../original-scene-present-ui-3d"
(
 cd "$base"
 sha256sum -c - <<'PINS'
b164cfdef341c08b32dfde80a177d928e6457bd12ebf1049a0c22b18756141b8  prepare.py
3db9343eadd64e58ecadae2557c1c02e275d46b1362cd60d68d95523ce2b42a1  route.patch
571969b18582d45e480612f9fdcf9cc20b6fcfeeda877636b6559caf1b9483ec  Scene3DPresentInfo.java
40fcf2515c854828ddbf30a758c44872e800bffc3182b25764143dfe6c6e647a  Scene3DPresentJniAdapter.java
PINS
)
mkdir -p "$out/classes";out=$(realpath "$out")
python3 -B "$base/prepare.py" "$out/route"
java -m jdk.compiler/com.sun.tools.javac.Main -cp "$host/classes" -d "$out/classes" \
 "$out/route/Scene3DInfo.java" "$out/route/Scene3DPresentInfo.java" "$out/route/Scene3DRoute.java" "$out/route/Scene3DPresentJniAdapter.java" \
 "$here"/src/io/opencore/voxelpreview/*.java
sha256sum "$host/libvoxelpreview.so" "$base/prepare.py" "$base/route.patch" "$base/Scene3DPresentInfo.java" "$base/Scene3DPresentJniAdapter.java" "$out/route/Scene3DInfo.java" "$out/route/Scene3DRoute.java" |awk '{n=$2;sub(/^.*\//,"",n);print $1,n}' > "$out/inputs.sha256"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true \
 timeout 120 java -Xcheck:jni -Djava.library.path="$host" -cp "$out/classes:$host/classes" io.opencore.voxelpreview.OwnedPerfHostTest > "$out/results.jsonl" 2> "$out/host.log"
