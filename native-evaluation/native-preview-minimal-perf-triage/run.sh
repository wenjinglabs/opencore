#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")"&&pwd);base=$(dirname "$here")
# Exact reviewed source and fixture helpers, fail if a later release
# silently replaces any of these sources.
(cd "$base";sha256sum -c "$here/fixture-sources.sha256" >/dev/null)
v="$base/voxel-opt";prod="$v/android/src/io/opencore/voxelpreview";snap="$v/streaming-preview-android";s="$snap/src/io/opencore/voxelpreview";stage="$v/streaming-benchmark-android";ss="$stage/src/io/opencore/voxelpreview"
list="$base/release-025-class-allowlist/reviewed-sources.sha256"
[[ "$(sha256sum "$list"|cut -d' ' -f1)" == 2d09a9f81e8bee731d1be4f7478875ff62a5471d1ae2315853dbe4ca2c716308 ]]
(cd "$v/android/src";sha256sum -c "$list" >/dev/null)
cmp "$s/StreamingNativeContract.java" "$prod/StreamingNativeContract.java";cmp "$s/StreamingSnapshot.java" "$prod/StreamingSnapshot.java"
for c in BenchmarkPlan BenchmarkRunner BenchmarkReport BenchmarkSession BenchmarkImportGate BenchmarkPlanBytes;do cmp "$ss/$c.java" "$prod/$c.java";done
tmp=$(mktemp -d);trap 'rm -rf "$tmp"' EXIT HUP INT TERM
mkdir "$tmp/snapshot" "$tmp/replay" "$tmp/fixtures" "$tmp/source"
# Exact authored source fixture version overlay previously independently
# reviewed; not JSON version transformation. Hash new source bytes.
python3 -B - "$v/triage" "$tmp/source" <<'PY'
import hashlib,sys
from pathlib import Path
base,out=map(Path,sys.argv[1:])
for name,want in [('Snapshot','a8861e103885868c3766ae2bbb13097f06fb8a1e60f8f973b6c58ac76a4e3e1b'),('Replay','38f8df6f9bec7a490fc6d86720b42df598ce568328cd782fc9ed39a154da080b')]:
 raw=(base/(name+'024LocalFixtures.java')).read_bytes()
 raw=raw.replace(b'0.24',b'0.25').replace(b'024LocalFixtures',b'025LocalFixtures')
 assert hashlib.sha256(raw).hexdigest()==want
 (out/(name+'025LocalFixtures.java')).write_bytes(raw)
PY
javac(){ java -XX:ActiveProcessorCount=2 -XX:+UseSerialGC -XX:-UsePerfData -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 "$@"; }
javac -d "$tmp/snapshot" "$prod/StreamingNativeContract.java" "$s/StreamingRoute.java" "$prod/StreamingSnapshot.java" "$s/StreamingInput.java" "$s/StreamingEntryGate.java" "$snap/tests/StreamingRouteContractTest.java" "$v/triage/Snapshot024LocalFixtures.java" "$tmp/source/Snapshot025LocalFixtures.java"
javac -d "$tmp/replay" "$prod/BenchmarkPlan.java" "$prod/BenchmarkRunner.java" "$prod/BenchmarkReport.java" "$prod/BenchmarkSession.java" "$prod/BenchmarkImportGate.java" "$prod/BenchmarkPlanBytes.java" "$ss/StreamingEntryGate.java" "$prod/StreamingNativeContract.java" "$stage/tests/BenchmarkAndroidContractTest.java" "$v/triage/Replay024LocalFixtures.java" "$tmp/source/Replay025LocalFixtures.java"
for ver in 024 025;do
 java -XX:ActiveProcessorCount=2 -XX:+UseSerialGC -XX:-UsePerfData -cp "$tmp/snapshot" "io.opencore.voxelpreview.Snapshot${ver}LocalFixtures" > "$tmp/fixtures/snapshot$ver.json"
 for mode in valid max partial prescope-native_status;do
  java -XX:ActiveProcessorCount=2 -XX:+UseSerialGC -XX:-UsePerfData -cp "$tmp/replay" "io.opencore.voxelpreview.Replay${ver}LocalFixtures" "$mode" > "$tmp/fixtures/replay$ver-$mode.json"
 done
done
python3 -B "$here/test_minimal.py" --fixtures "$tmp/fixtures" --private-parity "$tmp/cases.ndjson"
node "$here/worker-parity.mjs" "$base/native-preview-telemetry/src/schema.mjs" "$tmp/cases.ndjson"
