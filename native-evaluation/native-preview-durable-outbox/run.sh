#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")"&&pwd);base=$(dirname "$here")
emit="$base/voxel-opt/android/src/io/opencore/voxelpreview/ManualFeedback.java"
transport="$base/native-preview-report-transport/ManualReportTransport.java"
# Exact reviewed .25 local emitter and exact .24 offline ACK parser. No
# silent adoption of a later release source/schema.
test "$(sha256sum "$emit"|cut -d' ' -f1)" = 115e7e68b4737d12a7fab21a09372c848d15281758ec2cb40ba246f6b54b82b3
test "$(sha256sum "$transport"|cut -d' ' -f1)" = cde05dd7d379889b117dd85ed41da510acad4904d3291da28d9783b8685df12c
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
mkdir "$tmp/classes" "$tmp/fixtures";chmod 700 "$tmp/fixtures"
if command -v javac >/dev/null 2>&1;then compiler=javac;else compiler='java -m jdk.compiler/com.sun.tools.javac.Main';fi
$compiler -source 8 -target 8 -encoding UTF-8 -d "$tmp/classes" "$emit" "$transport" "$here/OutboxCodec.java" "$here/DurableOutbox.java" "$here/OutboxTest.java" "$here/OutboxWorkerFixture.java"
java -XX:ActiveProcessorCount=2 -XX:+UseSerialGC -XX:-UsePerfData -cp "$tmp/classes" io.opencore.voxelpreview.OutboxTest "$tmp/fixtures"
node "$here/local-worker-restart.mjs" "$tmp/classes" "$base/native-preview-telemetry"
