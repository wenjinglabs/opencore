#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -d "$out" "$here/WindowPlan.java" "$here/PreviewLifecycle.java" "$here/PreviewLifecycleTest.java"
java -cp "$out" io.opencore.voxelpreview.PreviewLifecycleTest
