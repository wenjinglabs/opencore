#!/usr/bin/env bash
# Candidate already built from exact final .25 archive. Test-only host fixtures.
set -euo pipefail
[[ $# == 3 ]]||{ echo 'usage: run-regression.sh EXACT_025_HOST_PROOF CANDIDATE_HOST OUT' >&2;exit 2;}
old=$(realpath "$1");cand=$(realpath "$2");out=$(realpath -m "$3");[[ ! -e "$out" ]];mkdir -m700 "$out"
cd "$out"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
unset LD_PRELOAD
for suite in SharedFiniteIsolationTest IndependentProfiles ReviewerFiniteProfiles SameJvmScene3Common;do
 mkdir -m700 "$suite"
 java -Xcheck:jni -ea -Xms96m -Xmx160m -Djava.library.path="$cand:$old/old100" -cp "$old/old100/classes" "io.opencore.voxelpreview.$suite" "$out/$suite" > "$suite.stdout" 2> "$suite.stderr"
 printf '%s exit0\n' "$suite"
 tail -n5 "$suite.stdout"
done
