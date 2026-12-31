#!/usr/bin/env bash
# Prove known fixture ordering limitation against exact unmodified baseline.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${JAVAC:?verified javac}"
stage="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
(cd "$stage" && sha256sum -c "$h/results/prior-artifacts.sha256" >/dev/null)
old="$stage/host";"$JAVAC" -cp "$old/classes" -d "$out" "$h/tests/BaselineIsolationOrder.java"
set +e
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -ea -Djava.library.path="$old" -cp "$out:$old/classes" io.opencore.voxelpreview.BaselineIsolationOrder "$(mktemp -d "$out/fixture.XXXXXXXX")" >"$out/order.log" 2>&1
result=$?
set -e
test "$result" -ne 0
grep -F 'AssertionError: old SWD1 actual' "$out/order.log"
echo 'PASS exact canonical baseline reproduces same invalid fixture ordering; run independent parked-SWD1 fixtures in their original separate JVMs.'
