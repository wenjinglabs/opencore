#!/usr/bin/env bash
# Actual selected candidate, unchanged GL calls/receipt and pixel parity.
set -euo pipefail
h=$(cd "$(dirname "$0")"&&pwd);p="$h/../scene3-transient-upload-study";: "${JAVAC:?verified javac}"
[[ $# == 3 ]]||{ echo 'usage: run-candidate-trace.sh EXACT_025_HOST_PROOF CANDIDATE_HOST OUT' >&2;exit 2;}
host=$(realpath "$1");libs=$(realpath "$2");out=$(realpath -m "$3");[[ ! -e "$out" ]];mkdir -m700 "$out";mkdir "$out/classes" "$out/private"
(cd "$p";sha256sum -c SHA256SUMS >/dev/null)
include="$host/old100/include";[[ "$(sha256sum "$include/jni.h"|cut -d' ' -f1)" == 5df9074457c041b372f2c68ff646d6e8600cd673a223885e8df21c44c94ec667 ]]
cc -O2 -fPIC -shared -Wall -Wextra -Werror -I "$include" "$p/trace-gl.c" -ldl -lpthread -Wl,--no-as-needed -l:libGLESv2.so.2 -o "$out/librendertrace.so"
"$JAVAC" -encoding UTF-8 -cp "$host/old100/classes" -d "$out/classes" "$p/RenderTrace.java" "$p/ProfileActualFinite.java"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true LD_PRELOAD="$out/librendertrace.so" java -Xcheck:jni -ea -Djava.library.path="$out:$libs:$host/old100" -cp "$out/classes:$host/old100/classes" io.opencore.voxelpreview.ProfileActualFinite "$out/private" > "$out/trace.csv"
cmp "$out/trace.csv" "$p/results/baseline-profile.csv"
echo 'PASS candidate actual 20 complete frame trace rows byte-identical original GL calls, uploads, receipt and exact RGBA+D24/default-swap digest'
