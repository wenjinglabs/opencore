#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
app="$(dirname "$here")/android/src/io/opencore/voxelpreview"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler='javac'; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -d "$out" "$here/SustainedTiming.java" "$here/Overhead.java" "$app/FrameTiming.java" "$app/CallbackPacer.java"
java -cp "$out" io.opencore.voxelpreview.Overhead
