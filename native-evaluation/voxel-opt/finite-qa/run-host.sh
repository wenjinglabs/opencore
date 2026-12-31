#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 1 ]]; then echo 'usage: run-host.sh OUTDIR' >&2; exit 2; fi
root="$(cd "$(dirname "$0")/.." && pwd)"; mkdir -p "$1"; out="$(realpath "$1")"
"$root/typed-inspector-qa/run-host.sh" "$out"
"${JAVAC:-javac}" -encoding UTF-8 -cp "$out/classes" -d "$out/classes" "$root/finite-qa/FiniteDemoGameTest.java"
tmp=$(mktemp -d "$out/finite-test.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
for phase in phase1 phase2; do
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "${JAVA:-java}" -Xcheck:jni -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.FiniteDemoGameTest "$phase" "$tmp"
done
