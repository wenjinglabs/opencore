#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")"&&pwd);n=$(dirname "$here");[[ $# == 3 && ! -e "$3" ]]||{ echo 'usage: make-fixtures.sh REVIEWED_024_STAGE VERIFIED_023_HOST_OR_JAVA_ONLY NEW_OUT (host provenance pinned via EXPECTED_HOST_SHA)' >&2;exit 2; }
root=$(realpath "$1")/native-evaluation;host=""; if [[ "$2" != "--java-only" ]]; then host=$(realpath "$2");fi; mkdir "$3";out=$(realpath "$3")
if [[ -n "$host" ]]; then [[ "${EXPECTED_HOST_SHA:-}" =~ ^[0-9a-f]{64}$ && "$(sha256sum "$host/libvoxelpreview.so"|cut -d' ' -f1)" == "$EXPECTED_HOST_SHA" ]]; fi
(cd "$root/native-preview-telemetry";sha256sum -c - <<'PINS'
4734a5c30cef987cf57a198cfc25f5b41116ee04f70597cfb9780240e7faf1dd  src/schema.mjs
c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc  src/worker.mjs
91980b1815290c4ac585e70fdecacd3d398b72f4fb1b3709bb6210cb9cad26f3  migrations/0001_native_preview.sql
PINS
)
v="$root/voxel-opt";prod="$v/android/src/io/opencore/voxelpreview";s="$v/streaming-preview-android/src/io/opencore/voxelpreview";p="$v/streaming-benchmark-android/src/io/opencore/voxelpreview";corpus="$v/streaming-benchmark-corpus"
[[ "$(sha256sum "$n/release-024-class-allowlist/reviewed-sources.sha256"|cut -d' ' -f1)" == 58aedcd2ff874e17eeb883a766ab1b6d57a6e31dd1bf2249572552625ad73bb7 ]]
(cd "$v/android/src";sha256sum -c "$n/release-024-class-allowlist/reviewed-sources.sha256" >/dev/null)
mkdir "$out/snapshot" "$out/replay" "$out/feedback" "$out/phone" "$out/corpus" "$out/corpus-023" "$out/corpus-024"
javac(){ java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 "$@"; }
cmp "$s/StreamingSnapshot.java" "$prod/StreamingSnapshot.java";cmp "$s/StreamingNativeContract.java" "$prod/StreamingNativeContract.java"
javac -d "$out/snapshot" "$prod/StreamingNativeContract.java" "$s/StreamingRoute.java" "$prod/StreamingSnapshot.java" "$s/StreamingInput.java" "$s/StreamingEntryGate.java" "$v/streaming-preview-android/tests/StreamingRouteContractTest.java" "$v/triage/Snapshot023LocalFixtures.java" "$v/triage/Snapshot024LocalFixtures.java"
for version in 023 024;do java -cp "$out/snapshot" "io.opencore.voxelpreview.Snapshot${version}LocalFixtures" > "$out/snapshot-$version.json";done
for c in BenchmarkPlan BenchmarkRunner BenchmarkReport BenchmarkSession BenchmarkImportGate BenchmarkPlanBytes;do cmp "$p/$c.java" "$prod/$c.java";done
javac -d "$out/replay" "$prod/BenchmarkPlan.java" "$prod/BenchmarkRunner.java" "$prod/BenchmarkReport.java" "$prod/BenchmarkSession.java" "$prod/BenchmarkImportGate.java" "$prod/BenchmarkPlanBytes.java" "$p/StreamingEntryGate.java" "$prod/StreamingNativeContract.java" "$v/streaming-benchmark-android/tests/BenchmarkAndroidContractTest.java" "$v/triage/Replay023LocalFixtures.java" "$v/triage/Replay024LocalFixtures.java"
for version in 023 024;do for mode in valid max partial prescope-start_proof prescope-clock prescope-interrupted prescope-deadline prescope-native_status;do
 java -cp "$out/replay" "io.opencore.voxelpreview.Replay${version}LocalFixtures" "$mode" > "$out/replay-$version-$mode.json";done;done
cmp "$root/native-preview-feedback-client/ManualFeedback.java" "$prod/ManualFeedback.java"
javac -d "$out/feedback" "$prod/ManualFeedback.java" "$root/native-preview-feedback-client/ManualFeedbackTest.java";java -cp "$out/feedback" io.opencore.voxelpreview.ManualFeedbackTest > "$out/coded.jsonl"
# Exact actual synthetic process probe report; not physical phone metrics.
javac -d "$out/phone" "$n/phone-process-boundary-probe/PhoneProcessBoundary.java" "$n/phone-process-boundary-probe/PhoneProcessBoundaryTest.java"
java -cp "$out/phone" io.opencore.voxelpreview.PhoneProcessBoundaryTest > "$out/phone-proof.txt";tail -1 "$out/phone-proof.txt" > "$out/phone-other-report.json"
python3 -B "$n/phone-process-boundary-probe/test_parser.py" "$out/phone-other-report.json"
if [[ -z "$host" ]]; then exit 0;fi
javac -cp "$host/classes" -d "$out/corpus" "$prod/BenchmarkPlan.java" "$prod/BenchmarkRunner.java" "$prod/BenchmarkReport.java" "$prod/BenchmarkSession.java" "$prod/StreamingNativeContract.java" "$corpus/CorpusTest.java"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
for ver in 023 024;do version="0.$((10#$ver)).0";java -Xcheck:jni -Djava.library.path="$host" -cp "$out/corpus:$host/classes" io.opencore.voxelpreview.CorpusTest "$version" "$out/corpus-$ver" "$corpus/plans-$ver/"*.json
python3 -B "$corpus/validate-corpus-reports.py" "$version" "$corpus/plans-$ver" "$out/corpus-$ver";done
