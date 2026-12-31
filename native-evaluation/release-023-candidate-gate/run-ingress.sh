#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")"&&pwd); root=$(cd "$here/../.."&&pwd); n="$root/native-evaluation"; [[ $# == 1 && ! -e "$1" ]] || exit 2
out="$1";mkdir -p "$out/snapshot" "$out/replay" "$out/fixtures";out=$(realpath "$out")
(cd "$n/native-preview-telemetry";sha256sum -c - <<'PINS'
7ca24eec8032aeaf59233c95130785e2acb39c9491f0be1c442f1e5880911597  src/schema.mjs
c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc  src/worker.mjs
PINS
)
v="$n/voxel-opt";s="$v/streaming-preview-android/src/io/opencore/voxelpreview";a="$v/android/src/io/opencore/voxelpreview";p="$v/streaming-benchmark-android/src/io/opencore/voxelpreview"
cmp "$s/StreamingSnapshot.java" "$a/StreamingSnapshot.java";cmp "$s/StreamingNativeContract.java" "$a/StreamingNativeContract.java"
java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -d "$out/snapshot" "$s/StreamingNativeContract.java" "$s/StreamingRoute.java" "$s/StreamingSnapshot.java" "$s/StreamingInput.java" "$s/StreamingEntryGate.java" "$v/streaming-preview-android/tests/StreamingRouteContractTest.java" "$v/triage/Snapshot022LocalFixtures.java"
java -cp "$out/snapshot" io.opencore.voxelpreview.Snapshot022LocalFixtures > "$out/fixtures/snapshot-022.json"
java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -d "$out/replay" "$p/BenchmarkPlan.java" "$p/BenchmarkRunner.java" "$p/BenchmarkReport.java" "$p/BenchmarkSession.java" "$p/BenchmarkImportGate.java" "$p/BenchmarkPlanBytes.java" "$p/StreamingEntryGate.java" "$a/StreamingNativeContract.java" "$v/streaming-benchmark-android/tests/BenchmarkAndroidContractTest.java" "$v/triage/Replay022LocalFixtures.java"
for mode in valid max partial prescope-start_proof prescope-clock prescope-interrupted prescope-deadline prescope-native_status;do
 java -cp "$out/replay" io.opencore.voxelpreview.Replay022LocalFixtures "$mode" >"$out/fixtures/replay-022-$mode.json"
done
node "$here/ingress.mjs" "$out/fixtures" "$root" | tee "$out/result.json"
