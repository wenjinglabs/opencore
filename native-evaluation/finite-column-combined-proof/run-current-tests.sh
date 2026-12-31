#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]]||{ echo 'usage: run-current-tests.sh COMBINED_PROOF HOST_HELPER PINNED_HOST_TESTS CURRENT_TESTS FRESH_OUT';exit 2;}
p="$(realpath "$1")";old="$(realpath "$2")/old100";t="$(realpath "$3")";cur="$(realpath "$4")";out="$(realpath -m "$5")";[[ ! -e "$out" ]]||exit 2;mkdir "$out"
cp="$cur/classes:$t/classes";libs="$p/host:$old"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
j=(java -Xcheck:jni -ea "-Djava.library.path=$libs" -cp "$cp")
for c in finite-player finite-session interaction metrics-host metrics-json;do mkdir "$out/$c";done
"${j[@]}" io.opencore.voxelpreview.FiniteScene3DManualActivityFlowHostTest "$out/finite-player"
"${j[@]}" io.opencore.voxelpreview.FiniteScene3DManualSessionHostTest "$out/finite-session"
"${j[@]}" io.opencore.voxelpreview.FiniteScene3DInteractiveHostTest "$out/interaction"
"${j[@]}" io.opencore.voxelpreview.FiniteContinuousMetricsHostTest "$out/metrics-host" "$out/metrics-json"
echo 'PASS current .27 actual player/manual/interactive/local diagnostics host controller, no app UI/display or network'
