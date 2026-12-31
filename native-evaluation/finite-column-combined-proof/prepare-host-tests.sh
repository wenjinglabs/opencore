#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../.."&&pwd)";qa="$repo/native-evaluation"
: "${JAVAC:?verified JDK21}" "${ANDROID_JAR:?verified Android SDK35}"
[[ $# == 3 ]]||{ echo 'usage: prepare-host-tests.sh COMPLETED_A_ARM_PROOF FRESH_OUT EXACT_REVIEWED_PRIOR_UI_GENERATED';exit 2;}
prior_ui="$(realpath "$3")"
a="$(realpath "$1")";out="$(realpath -m "$2")";[[ ! -e "$out" ]]||exit 2;mkdir -p "$out/classes"
classes="$out/classes";ne="$a/source/native-evaluation";f="$(realpath "$(cat "$a/generated-pointer")")"
r="$qa/voxel-opt/release-025-native-preparation/results"
[[ "$(sha256sum "$r/host-test-source.sha256"|cut -d' ' -f1)" == 50b86e2b33d7f1aff0b0d308d64a89f29715e559e37583216f0f756f36009885 ]]
(cd "$repo";sha256sum -c "$r/host-test-source.sha256" >/dev/null)
"$JAVAC" -encoding UTF-8 -d "$classes" "$qa/voxel-opt/typed-inspector-qa/java/io/opencore/voxelpreview/"*.java
mkdir "$out/streaming-java"
sed 's/System.loadLibrary("streamingpreview")/System.loadLibrary("voxelpreview")/' "$qa/streaming-android-preview/tests/io/opencore/voxelpreview/StreamingPreviewActivity.java" >"$out/streaming-java/StreamingPreviewActivity.java"
sed 's/System.loadLibrary("streamingpreview")/System.loadLibrary("hostegl")/' "$qa/streaming-android-preview/tests/io/opencore/voxelpreview/StreamingHostEgl.java" >"$out/streaming-java/StreamingHostEgl.java"
cp "$qa/streaming-android-preview/tests/io/opencore/voxelpreview/StreamingHostTest.java" "$out/streaming-java/"
"$JAVAC" -encoding UTF-8 -cp "$classes" -d "$classes" "$out/streaming-java/"*.java
"$JAVAC" -encoding UTF-8 -cp "$classes" -d "$classes" "$qa/streaming-editable-android/tests/android/content/Context.java" "$qa/streaming-editable-android/tests/io/opencore/voxelpreview/"*.java "$qa/streaming-editable-android/tests/combined/CombinedEditableIsolationTest.java"
python3 -B "$qa/original-scene-present-jni-3d/tests/extend-tests.py" "$out/scene3-java" voxelpreview
"$JAVAC" -encoding UTF-8 -cp "$classes" -d "$classes" "$out/scene3-java/"*.java
mkdir "$out/edit3-java";edit3="$ne/multi-y-editable-jni"
for f0 in "$edit3/tests/io/opencore/voxelpreview/"*.java;do sed 's/System.loadLibrary("editable3d")/System.loadLibrary("voxelpreview")/' "$f0" >"$out/edit3-java/$(basename "$f0")";done
"$JAVAC" -encoding UTF-8 -cp "$classes" -d "$classes" "$out/edit3-java/"*.java "$edit3/tests/combined/CombinedEditable3DIsolationTest.java" "$qa/scene3-common-023/tests/SameJvmScene3Common.java" "$qa/voxel-opt/finite-qa/FiniteDemoGameTest.java"
mkdir "$out/finite-java";finite="$ne/multi-y-finite-jni"
for f0 in "$f/tests/FiniteScene3DPreview.java" "$f/tests/FiniteScene3DHostEgl.java" "$finite/tests/io/opencore/voxelpreview/"*.java;do sed 's/loadLibrary("finite3d")/loadLibrary("voxelpreview")/' "$f0" >"$out/finite-java/$(basename "$f0")";done
"$JAVAC" -encoding UTF-8 -cp "$classes" -d "$classes" "$out/finite-java/"*.java "$h/TraceFiniteVariant.java"
# Existing reviewed F256 Java typed manual route parser/session/actor gate.
ui="$qa/multi-y-finite-ui"
[[ "$(sha256sum "$ui/results/SHA256SUMS"|cut -d' ' -f1)" == a6a5060f2c90604180bb0385392f0d684dff9bbd48c26b37f4ce7bba9e34838f ]]
(cd "$ui";sha256sum -c results/SHA256SUMS >/dev/null)
gen="$out/ui-generated";uclasses="$out/ui-classes";mkdir "$gen" "$uclasses" "$out/ui-sdk"
# Prior .25 generator intentionally refuses the current .27 finite gate;
# use its independently frozen exact generated leaves, not a bypass or
# mutation of current source. Verify every leaf against its reviewed
# manifest before copying. No new generated UI is claimed.
(cd "$prior_ui";sha256sum -c "$ui/results/generated.sha256" >/dev/null)
python3 - "$prior_ui" "$gen" "$ui/results/generated.sha256" <<'INNER'
from pathlib import Path
import sys,hashlib
a,b,m=map(Path,sys.argv[1:])
for line in m.read_text().splitlines():
 v,n=line.split(maxsplit=1);p=Path(n);assert not p.is_absolute()and '..' not in p.parts
 s=(a/p).read_bytes();assert hashlib.sha256(s).hexdigest()==v
 q=b/p;q.parent.mkdir(parents=True,exist_ok=True);q.write_bytes(s)
INNER
(cd "$gen";sha256sum -c "$ui/results/generated.sha256" >/dev/null)
s=("$gen/EglOwnerLoop.java" "$gen/StreamingEntryGate.java" "$gen/FiniteScene3DRoute.java" "$gen/FiniteScene3DExecution.java" "$gen/FiniteScene3DCpuPort.java" "$gen/FiniteScene3DOwnerPort.java" "$gen/FiniteScene3DManualSession.java" "$gen/FiniteScene3DEntryHandoff.java" "$ui/FiniteScene3DInfo.java" "$ui/FiniteScene3DActionProof.java")
"$JAVAC" -encoding UTF-8 -source 8 -target 8 -cp "$ANDROID_JAR" -d "$out/ui-sdk" "${s[@]}" "$gen/FiniteScene3DJniCalls.java" "$gen/FiniteScene3DPreview.java"
"$JAVAC" -encoding UTF-8 -d "$uclasses" "${s[@]}" "$gen/EditableScene3DInfo.java" "$qa/multi-y-editable-ui-3d/EditableScene3DInfoTest.java" "$ui/FiniteScene3DInfoTest.java" "$ui/FiniteScene3DManualSessionTest.java"
java -cp "$uclasses" io.opencore.voxelpreview.FiniteScene3DInfoTest
java -cp "$uclasses" io.opencore.voxelpreview.FiniteScene3DManualSessionTest
"$JAVAC" -encoding UTF-8 -cp "$uclasses:$classes" -d "$uclasses" "$gen/FiniteScene3DJniCalls.java" "$ui/FiniteScene3DManualSessionHostTest.java"
echo 'PASS fresh pinned legacy and F256 host declarations, actual prior typed session Java SDK compile and pure tests'
