#!/usr/bin/env bash
# Current .27 controller/interactive/local-diagnostics host-only tests.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../.."&&pwd)";ne="$repo/native-evaluation"
: "${JAVAC:?verified JDK21}"
[[ $# == 3 ]]||{ echo 'usage: prepare-current-tests.sh FRESH_PINNED_HOST_TESTS REVIEWED_027_METRICS_TEST_DIR FRESH_OUT';exit 2;}
t="$(realpath "$1")";m="$(realpath "$2")";out="$(realpath -m "$3")";[[ ! -e "$out" ]]||exit 2;mkdir -p "$out/classes" "$out/metrics-tests"
s="$ne/voxel-opt/android/src/io/opencore/voxelpreview"
# Verify exact actual .27 Java source from header proof; prior frozen test
# sources all reviewed, generated .27 metrics tests are exact version rebase.
(cd "$ne/voxel-opt/android/src";sha256sum -c "$h/results/java-027-source.sha256" >/dev/null)
for line in "multi-y-finite-ui:a6a5060f2c90604180bb0385392f0d684dff9bbd48c26b37f4ce7bba9e34838f" "multi-y-finite-android:3ddda0ce4773f54d15799c21476a87121dfce601e34f28d7ce3b9643a5688152" "multi-y-finite-interactive-android:ae3c6edb36c889e60704bd06b208c6f978d9491da7fcd8736ea1dad4ef1d96c0";do
 name="${line%:*}";hash="${line#*:}";p="$ne/$name"
 [[ "$(sha256sum "$p/results/SHA256SUMS"|cut -d' ' -f1)" == "$hash" ]];(cd "$p";sha256sum -c results/SHA256SUMS >/dev/null)
done
gate="$ne/voxel-opt/release-027-version-preparation/results/gate.json"
python3 - "$m" "$out/metrics-tests" "$gate" <<'PY'
import hashlib,json,sys
from pathlib import Path
a,b,p=map(Path,sys.argv[1:]);g=json.loads(p.read_text())['metrics_tests']
for n,v in sorted(g.items()):
 if n.endswith('.java'):
  z=(a/n).read_bytes();assert hashlib.sha256(z).hexdigest()==v;(b/n).write_bytes(z)
assert len(list(b.glob('*.java')))==3
print('PASS exact three reviewed .27 metrics test leaves')
PY
F="$ne/multi-y-finite-ui";B="$ne/multi-y-finite-android/tests"
find "$s" -maxdepth 1 \( -name 'FiniteScene3D*.java' -o -name 'FiniteContinuousMetrics.java' \) ! -name '*ManualActivity.java'|LC_ALL=C sort >"$out/source-list"
printf '%s\n' "$s/EglOwnerLoop.java" "$s/StreamingEntryGate.java" "$s/EditableScene3DInfo.java" "$s/Scene3DTouchInput.java" "$ne/multi-y-editable-ui-3d/EditableScene3DInfoTest.java" "$F/FiniteScene3DInfoTest.java" "$F/FiniteScene3DManualSessionTest.java" "$F/FiniteScene3DManualSessionHostTest.java" "$B/FiniteScene3DManualFormIntentTest.java" "$B/FiniteScene3DManualActivityFlowHostTest.java" "$ne/multi-y-finite-interactive-android/tests/FiniteScene3DInteractiveTickerTest.java" "$ne/multi-y-finite-interactive-android/tests/FiniteScene3DInteractiveHostTest.java" "$out/metrics-tests/FiniteContinuousMetricsTest.java" "$out/metrics-tests/FiniteContinuousMetricsTickerTest.java" "$out/metrics-tests/FiniteContinuousMetricsHostTest.java" >>"$out/source-list"
"$JAVAC" -encoding UTF-8 -cp "$t/classes" -d "$out/classes" @"$out/source-list"
cp="$out/classes:$t/classes"
for c in FiniteScene3DInfoTest FiniteScene3DManualSessionTest FiniteScene3DManualFormIntentTest FiniteScene3DInteractiveTickerTest;do java -cp "$cp" "io.opencore.voxelpreview.$c";done
mkdir "$out/metrics-forms"
java -cp "$cp" io.opencore.voxelpreview.FiniteContinuousMetricsTest "$out/metrics-forms"
java -cp "$cp" io.opencore.voxelpreview.FiniteContinuousMetricsTickerTest "$out/metrics-forms"
echo 'PASS current .27 exact Java finite host controller + local metrics pure tests'
