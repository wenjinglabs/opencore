#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -d "$out" "$here/../native-preview-feedback-client/ManualFeedback.java" "$here/"*.java
java -cp "$out" io.opencore.voxelpreview.ManualReportTransportTest
java -cp "$out" io.opencore.voxelpreview.WorkerAckFixture emit >"$out/event.jsonl"
node "$here/worker-ack-local.mjs" "$out/event.jsonl" "$out/worker.tsv"
java -cp "$out" io.opencore.voxelpreview.WorkerAckFixture "$out/worker.tsv"
