#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")"&&pwd); base=$(dirname "$here");repo=$(dirname "$base");v="$base/voxel-opt";prod="$v/android/src/io/opencore/voxelpreview"
[[ $# == 2 && ! -e "$2" ]]||{ echo 'usage: make-fixtures.sh VERIFIED_023_HOST_OUT NEW_OUT' >&2; exit 2; };host=$(realpath "$1");out="$2";mkdir "$out";out=$(realpath "$out")
[[ "$(sha256sum "$host/libvoxelpreview.so"|cut -d' ' -f1)" == 37baefdc6894d7fb9d6fb714c8d3276c815805d10fd9acc7bdd629ba27ac2a2a ]]
# Exact signed Java/source identities (read-only Git commit + approved source list).
python3 -B "$base/release-023-candidate-gate/verify-final-sources.py" --repo "$repo" > "$out/signed-source-proof.json"
# If the active checkout has moved since release, refuse rather than compiling
# latest source from another candidate. Exact independently reviewed intended
# production source list gives a stronger identity than version text alone.
(cd "$v/android/src";sha256sum -c "$base/release-023-class-allowlist/reviewed-sources.sha256" >/dev/null)
# Exact selected commit versions of authored synthetic fixture files/corpus.
python3 -B - "$repo" "$base" <<'PY'
import sys,subprocess,pathlib
repo,base=map(pathlib.Path,sys.argv[1:]);commit='6cf9ad3f26fde5bed134ab840fdb143cdd66a192'
paths=[base/'voxel-opt/triage'/x for x in ('Snapshot022LocalFixtures.java','Snapshot023LocalFixtures.java','Replay022LocalFixtures.java','Replay023LocalFixtures.java','streaming_plan_replay.py','streaming_snapshot.py','triage.py')]
for sub in ('streaming-preview-android','streaming-benchmark-android'):
 d=base/'voxel-opt'/sub;paths.extend(d.glob('src/io/opencore/voxelpreview/*.java'));paths.extend(d.glob('tests/*.java'))
corpus=base/'voxel-opt/streaming-benchmark-corpus';paths.extend(corpus/f for f in ('CorpusTest.java','validate-corpus-reports.py'))
for version in ('021','022','023'):paths.extend((corpus/('plans-'+version)).glob('*.json'))
paths.append(base/'native-preview-feedback-client/ManualFeedbackTest.java')
for f in paths:
  got=subprocess.check_output(['git','-C',str(repo),'show',commit+':'+f.relative_to(repo).as_posix()]);assert got==f.read_bytes(),f.name
print('PASS exact signed commit fixture and signed production source pins')
PY
snap="$v/streaming-preview-android";s="$snap/src/io/opencore/voxelpreview";stage="$v/streaming-benchmark-android";ss="$stage/src/io/opencore/voxelpreview";corpus="$v/streaming-benchmark-corpus"
mkdir "$out/snapshot" "$out/replay" "$out/feedback" "$out/corpus" "$out/corpus-reports-022" "$out/corpus-reports-023"
javac(){ java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 "$@"; }
cmp "$s/StreamingSnapshot.java" "$prod/StreamingSnapshot.java";cmp "$s/StreamingNativeContract.java" "$prod/StreamingNativeContract.java"
javac -d "$out/snapshot" "$prod/StreamingNativeContract.java" "$s/StreamingRoute.java" "$prod/StreamingSnapshot.java" "$s/StreamingInput.java" "$s/StreamingEntryGate.java" "$snap/tests/StreamingRouteContractTest.java" "$v/triage/Snapshot022LocalFixtures.java" "$v/triage/Snapshot023LocalFixtures.java"
for ver in 022 023;do java -cp "$out/snapshot" "io.opencore.voxelpreview.Snapshot${ver}LocalFixtures" > "$out/snapshot-$ver.json";done
for c in BenchmarkPlan BenchmarkRunner BenchmarkReport BenchmarkSession BenchmarkImportGate BenchmarkPlanBytes;do cmp "$ss/$c.java" "$prod/$c.java";done
javac -d "$out/replay" "$prod/BenchmarkPlan.java" "$prod/BenchmarkRunner.java" "$prod/BenchmarkReport.java" "$prod/BenchmarkSession.java" "$prod/BenchmarkImportGate.java" "$prod/BenchmarkPlanBytes.java" "$ss/StreamingEntryGate.java" "$prod/StreamingNativeContract.java" "$stage/tests/BenchmarkAndroidContractTest.java" "$v/triage/Replay022LocalFixtures.java" "$v/triage/Replay023LocalFixtures.java"
for ver in 022 023;do for mode in valid max partial prescope-start_proof prescope-clock prescope-interrupted prescope-deadline prescope-native_status;do
 java -cp "$out/replay" "io.opencore.voxelpreview.Replay${ver}LocalFixtures" "$mode" > "$out/replay-$ver-$mode.json"
done;done
javac -d "$out/feedback" "$prod/ManualFeedback.java" "$base/native-preview-feedback-client/ManualFeedbackTest.java"
java -cp "$out/feedback" io.opencore.voxelpreview.ManualFeedbackTest > "$out/coded.jsonl"
javac -cp "$host/classes" -d "$out/corpus" "$prod/BenchmarkPlan.java" "$prod/BenchmarkRunner.java" "$prod/BenchmarkReport.java" "$prod/BenchmarkSession.java" "$prod/StreamingNativeContract.java" "$corpus/CorpusTest.java"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
for ver in 022 023;do n=$((10#$ver));
 java -Xcheck:jni -Djava.library.path="$host" -cp "$out/corpus:$host/classes" io.opencore.voxelpreview.CorpusTest "0.$n.0" "$out/corpus-reports-$ver" "$corpus/plans-$ver/"*.json
 python3 -B "$corpus/validate-corpus-reports.py" "0.$n.0" "$corpus/plans-$ver" "$out/corpus-reports-$ver"
done
