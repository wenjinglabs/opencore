#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; out="$(mktemp -d)";trap 'rm -rf "$out"' EXIT
if command -v javac >/dev/null; then javac -encoding UTF-8 -d "$out" "$here/CallbackAdvisor.java" "$here/AdvisorTest.java"
else java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -d "$out" "$here/CallbackAdvisor.java" "$here/AdvisorTest.java"; fi
java -cp "$out" io.opencore.voxelpreview.AdvisorTest
