#!/usr/bin/env bash
# Re-run the already-approved exact F256 Java session on actual restored
# combined126 host. No Android Activity/launcher/manifest/source edits.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../../.."&&pwd)";ne="$repo/native-evaluation";ui="$ne/multi-y-finite-ui"
: "${JAVAC:?verified javac}" "${ANDROID_JAR:?verified SDK35}"
[[ $# == 2 ]] || { echo 'usage: run-f256-session-host.sh HOST_PROOF OUT' >&2;exit 2; }
host="$(realpath "$1")";out="$(realpath -m "$2")";mkdir -p "$out"
case "$out/" in "$repo/"*)echo 'external scratch only';exit 2;;esac
[[ -z "$(ls -A "$out")" ]]
[[ "$(sha256sum "$ui/results/SHA256SUMS"|cut -d' ' -f1)" == a6a5060f2c90604180bb0385392f0d684dff9bbd48c26b37f4ce7bba9e34838f ]]
(cd "$ui";sha256sum -c results/SHA256SUMS >/dev/null)
cmp "$host/source/source-closure.sha256" "$h/results/common-source-331.sha256"
(cd "$host/source";sha256sum -c source-closure.sha256 >/dev/null)
"$h/tests/verify-old-host.py" "$host/old100"
python3 - "$host" <<'PY'
from pathlib import Path
import re,subprocess,sys
p=Path(sys.argv[1]);expected=set(re.findall(r'\b(Java_\w+);',(p/'full-host.map').read_text()))
assert len(expected)==153
for mode in ('separate','common'):
 actual={x.split()[-1] for x in subprocess.check_output(['nm','-D','--defined-only',str(p/mode/'libvoxelpreview.so')],text=True).splitlines()}
 assert actual==expected
PY
gen="$out/generated";classes="$out/classes";mkdir "$gen" "$classes" "$out/sdk"
python3 -B "$ui/prepare.py" "$gen"
(cd "$gen";sha256sum -c "$ui/results/generated.sha256" >/dev/null)
src=("$gen/EglOwnerLoop.java" "$gen/StreamingEntryGate.java" "$gen/FiniteScene3DRoute.java" "$gen/FiniteScene3DExecution.java" "$gen/FiniteScene3DCpuPort.java" "$gen/FiniteScene3DOwnerPort.java" "$gen/FiniteScene3DManualSession.java" "$gen/FiniteScene3DEntryHandoff.java" "$ui/FiniteScene3DInfo.java" "$ui/FiniteScene3DActionProof.java")
"$JAVAC" -encoding UTF-8 -source 8 -target 8 -cp "$ANDROID_JAR" -d "$out/sdk" "${src[@]}" "$gen/FiniteScene3DJniCalls.java" "$gen/FiniteScene3DPreview.java"
echo 'PASS exact reviewed F256 controller Android SDK Java8 (no Activity)'
"$JAVAC" -encoding UTF-8 -d "$classes" "${src[@]}" "$gen/EditableScene3DInfo.java" "$ne/multi-y-editable-ui-3d/EditableScene3DInfoTest.java" "$ui/FiniteScene3DInfoTest.java" "$ui/FiniteScene3DManualSessionTest.java"
java -cp "$classes" io.opencore.voxelpreview.FiniteScene3DInfoTest
java -cp "$classes" io.opencore.voxelpreview.FiniteScene3DManualSessionTest
# Existing combined host production-shaped binder + Context + EGL fixture.
old="$host/old100";"$JAVAC" -encoding UTF-8 -cp "$classes:$old/classes" -d "$classes" "$gen/FiniteScene3DJniCalls.java" "$ui/FiniteScene3DManualSessionHostTest.java"
for mode in separate common;do
 echo "===== actual F256 typed session on $mode ====="
 p="$(mktemp -d "$out/session.XXXXXXXX")"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -ea "-Djava.library.path=$host/$mode:$old" -cp "$classes:$old/classes" io.opencore.voxelpreview.FiniteScene3DManualSessionHostTest "$p"
done
echo 'PASS exact reviewed F256 Java session on both actual combined126 host DSOs'
