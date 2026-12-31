#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
out=${1:-$(mktemp -d)}
python3 "$here/prepare.py" "$out"
r="$out/native-evaluation";v="$r/voxel-opt";a="$v/android"
"$r/native-preview-feedback-client/run.sh"
"$v/manual-feedback-android/tests/run-stage-tests.sh" "$a"
"$here/manifest-negative.py" "$out"
"$here/candidate-ingress-gate.sh" "$out"
(cd "$v/triage" && python3 -B -m unittest test_triage test_sustained_triage test_streaming_snapshot test_streaming_plan_replay test_compare_sustained test_present_stats)
"$r/native-preview-report-transport/run.sh" # old exact offline ingress policy remains released-only
"$v/streaming-benchmark-android/tests/run-stage-tests.sh" "$a"
"$v/streaming-editable-ui-android/tests/run-stage-tests.sh" "$a"
"$v/streaming-preview-android/tests/run-integration-gate.sh" "$a"
python3 "$a/tests/world_slot_gate_contract.py"
python3 "$a/tests/typed_world_ui_contract.py"
python3 "$a/tests/finite_demo_production_contract.py"
if [ -n "${ANDROID_JAR:-}" ] && [ -n "${BUILD_TOOLS:-}" ]; then
  mkdir "$out/classes" "$out/dex"
  if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
  $compiler -source 8 -target 8 -classpath "$ANDROID_JAR" -encoding UTF-8 -d "$out/classes" $(find "$a/src" -name '*.java')
  "$BUILD_TOOLS/d8" --lib "$ANDROID_JAR" --min-api 29 --output "$out/dex" $(find "$out/classes" -name '*.class')
  "$BUILD_TOOLS/aapt2" link -I "$ANDROID_JAR" --manifest "$a/AndroidManifest.xml" -o "$out/manifest-only.apk"
  wc -c "$out/dex/classes.dex"
  "$BUILD_TOOLS/aapt2" dump badging "$out/manifest-only.apk" | head -4
fi
echo "PASS isolated 0.21 local prep; stage=$out (no production Activity implementation or signed APK)"
