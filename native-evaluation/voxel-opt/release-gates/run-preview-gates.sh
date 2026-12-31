#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Local reproducibility gate, never signs, installs, uploads or deploys.
set -euo pipefail
if [[ $# != 4 ]]; then
  echo "usage: $0 0.21.0|0.22.0 candidate|released expected-native-sha256 new-private-output-dir" >&2; exit 2
fi
version="$1"; state="$2"; expected="$3"; out="$4"
case "$version" in 0.21.0|0.22.0) ;; *) echo 'exact reviewed release only' >&2; exit 2;; esac
case "$state" in candidate|released) ;; *) echo 'explicit ingress state required' >&2; exit 2;; esac
[[ "$expected" =~ ^[0-9a-f]{64}$ ]]
: "${TOOLS:?verified local Android SDK/NDK wrapper root}" "${RUSTC:?verified local Rust}" "${NDK:?verified local NDK}" "${JAVAC:?verified local Java compiler}" "${ANDROID_JAR:?explicit trusted compile SDK android.jar}"
[[ -f "$ANDROID_JAR" ]]
# Select an actual committed source tree, not a mutable checkout. The native
# generation steps deliberately write three generated files in the archived copy.
here="$(cd "$(dirname "$0")" && pwd -P)"
repo="$(git -C "$here" rev-parse --show-toplevel)"
repo="$(realpath "$repo")"
commit="$(git -C "$repo" rev-parse --verify --end-of-options "${SOURCE_COMMIT:-HEAD}^{commit}")"
tree="$(git -C "$repo" rev-parse "$commit^{tree}")"
parent="$(realpath "$(dirname "$out")")"
out="$parent/$(basename "$out")"
case "$out/" in "$repo/"*) echo 'output must be outside source checkout' >&2; exit 2;; esac
# Resolve input tool paths before running the archive. Output directory must
# be entirely new; no removal or replacement on failure.
TOOLS="$(realpath "$TOOLS")"; RUSTC="$(realpath "$RUSTC")"; NDK="$(realpath "$NDK")"; JAVAC="$(realpath "$JAVAC")"; ANDROID_JAR="$(realpath "$ANDROID_JAR")"
(umask 077; mkdir -- "$out")
out="$(realpath "$out")"
mkdir "$out/source"
git -C "$repo" archive "$commit" native-evaluation | tar -x -C "$out/source"
printf 'source_commit=%s\nsource_tree=%s\n' "$commit" "$tree" >"$out/source-identity.txt"
repo="$out/source"; p="$repo/native-evaluation/voxel-opt"
python3 -B - "$p/android/AndroidManifest.xml" "$version" <<'PY'
from pathlib import Path
import sys,xml.etree.ElementTree as ET
a="{http://schemas.android.com/apk/res/android}";root=ET.parse(sys.argv[1]).getroot()
assert root.get("package")=="io.opencore.voxelpreview"
assert root.get(a+"versionName")==sys.argv[2] and root.get(a+"versionCode")==sys.argv[2].split(".")[1]
assert not root.findall("uses-permission")
PY
# Check actual current local ingress policy before any worker work. No HTTP.
node --input-type=module - "$p/../native-preview-telemetry/src/schema.mjs" "$version" "$state" <<'JS'
import {pathToFileURL} from 'node:url';
const {strictJSON,validate}=await import(pathToFileURL(process.argv[2]).href);
const row={schema_version:1,event_id:"12345678-1234-4abc-8abc-123456789abc",kind:"feedback",app_version:process.argv[3],payload:{category:"other",code:"other"}};
let accepted=false;try{validate(strictJSON(JSON.stringify(row)));accepted=true;}catch(_){}
if(accepted!==(process.argv[4]==='released')) throw Error('exact local ingress state differs from requested candidate/released state');
JS
export TOOLS RUSTC NDK JAVAC
run() { local file="$1"; shift; "$@" >"$out/$file.log" 2>&1; printf 'PASS %s\n' "$file"; }
run native bash "$p/native/build.sh" "$out/native"
[[ "$(sha256sum "$out/native/libvoxelpreview.so" | cut -d' ' -f1)" == "$expected" ]]
run host-jni bash "$p/finite-qa/run-host.sh" "$out/host"
export HOST_JNI_DIR="$out/host" SOURCE_DIR="$p/android/src/io/opencore/voxelpreview" FULL=1
(
 for t in input_contract.py stats_contract.py exit_contract.py frame_timing_contract.py callback_pacer_contract.py world_backup_contract.py typed_inspector_contract.py typed_viewer_contract.py native_mod_inspector_contract.py creative_material_contract.py world_slot_gate_contract.py typed_world_ui_contract.py sustained_production_contract.py finite_demo_production_contract.py; do
   python3 -B "$p/android/tests/$t"
 done
) >"$out/host-java.log" 2>&1
echo 'PASS host-java'
run streaming-contract bash "$p/streaming-preview-android/tests/run-contract.sh"
run streaming-jni bash "$p/streaming-preview-android/tests/run-jni-route.sh"
run streaming-entry bash "$p/streaming-preview-android/tests/run-integration-gate.sh" "$p/android"
run benchmark-ui bash "$p/streaming-benchmark-android/tests/run-stage-tests.sh" "$p/android"
run editable-ui bash "$p/streaming-editable-ui-android/tests/run-stage-tests.sh" "$p/android"
run editable-route bash "$p/../streaming-editable-route-check/run.sh" "$out/host"
run feedback-encoder bash "$p/../native-preview-feedback-client/run.sh" "$state"
run feedback-ui bash "$p/manual-feedback-android/tests/run-stage-tests.sh" "$p/android" "$state"
if [[ "$state" == candidate ]]; then
  case "$version" in 0.21.0) prep=021;; 0.22.0) prep=022;; esac
  run candidate-ingress bash "$p/release-$prep-preparation/candidate-ingress-gate.sh" "$repo"
else
  run released-worker bash "$p/../native-preview-telemetry/test/run-local.sh"
fi
run explicit-simulated-transport bash "$p/../native-preview-report-transport/run.sh"
(cd "$p/triage" && env -u NATIVE_PREVIEW_SYNTHETIC_FIXTURES python3 -B -m unittest discover -p 'test_*.py') >"$out/triage.log" 2>&1
echo 'PASS triage'
run explicit-present bash "$p/../original-scene-present-ui-3d/run.sh"
run owner-glue bash "$p/../original-scene-owner-route-glue/run.sh"
JAR="${ANDROID_JAR:?explicit trusted compile SDK android.jar}"
run manual bash "$p/../original-scene-manual-activity-3d/run.sh" "$JAVAC" "$JAR" "$out/host"
phase=release
if [[ "$version" == 0.22.0 ]]; then
  run interactive-core bash "$p/../original-scene-interactive-3d/run.sh" "$JAVAC" "$JAR" "$out/host"
  run interactive-ui bash "$p/../original-scene-interactive-ui-3d/run.sh" "$JAVAC" "$JAR" "$out/host"
  phase=interactive-release
fi
(cd "$p/../original-scene-android-release-gate" && SCENE3D_STAGE="$p" SCENE3D_PHASE="$phase" python3 -B -m unittest -v test_gate) >"$out/release-source-gate.log" 2>&1
echo 'PASS release source gate'
printf 'version=%s\nstate=%s\nnative_sha256=%s\nstatus=verified_local_gates_only\nphysical_install_tested=false\nsource_commit=%s\nsource_tree=%s\n' "$version" "$state" "$expected" "$commit" "$tree" >"$out/summary.txt"
