#!/bin/bash
# Run exact candidate local gates in an already prepared disposable source tree.
set -euo pipefail
[[ $# == 1 ]] || { echo "usage: $0 PRIVATE_STAGED_REPO" >&2; exit 2; }
here="$(cd "$(dirname "$0")" && pwd -P)"
stage="$(realpath "$1")"; repo="$(cd "$here/../../.." && pwd -P)"
case "$stage/" in "$repo/"*) echo 'stage must be outside source repository' >&2; exit 2;; esac
: "${HOST_JNI_DIR:?verified actual combined host JNI output}"
p="$stage/native-evaluation/voxel-opt"; w="$stage/native-evaluation/native-preview-telemetry"
# Protect the historical released Worker source and storage migration.
for f in src/schema.mjs src/worker.mjs migrations/0001_native_preview.sql; do
  pin="$(awk -v path="native-evaluation/native-preview-telemetry/$f" '$2==path {print $1}' "$here/base.sha256")"
  [[ "$pin" =~ ^[0-9a-f]{64}$ ]]
  [[ "$(sha256sum "$w/$f" | cut -d' ' -f1)" == "$pin" ]]
done
bash "$stage/native-evaluation/native-preview-feedback-client/run.sh" candidate
bash "$p/manual-feedback-android/tests/run-stage-tests.sh" "$p/android" candidate
bash "$p/streaming-benchmark-android/tests/run-stage-tests.sh" "$p/android"
bash "$p/streaming-editable-ui-android/tests/run-stage-tests.sh" "$p/android"
bash "$here/candidate-ingress-gate.sh" "$stage"
CANDIDATE_WORKER_SCHEMA="$w/src/schema.mjs" bash "$p/streaming-benchmark-corpus/run.sh" 0.24.0
(cd "$p/triage" && env -u NATIVE_PREVIEW_SYNTHETIC_FIXTURES python3 -B -m unittest discover -p 'test_*.py')
bash "$w/test/run-local.sh"
bash "$stage/native-evaluation/native-preview-report-transport/run.sh"
