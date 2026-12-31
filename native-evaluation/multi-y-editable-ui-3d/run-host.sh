#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
: "${D224_COMBINED:?verified final combined 100-JNI host directory}" "${D224_CONTEXT_CLASSES:?trusted existing host-only android Context classes}"
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT HUP INT TERM
# Captured final reviewed combined proof and exact standalone native test
# helper class. No production Android copy, JNI/GL implementation duplication,
# or arbitrary real user file source.
expected=e5841ddde8a2c022c22e593a54b0719dc5ecca60d80497411d83154b13551cfe
actual=$(sha256sum "$D224_COMBINED/libvoxelpreview.so"|cut -d' ' -f1)
[ "$expected" = "$actual" ]
if command -v javac >/dev/null;then compiler=javac;else compiler='java -m jdk.compiler/com.sun.tools.javac.Main';fi
cp="$D224_COMBINED/classes:$D224_CONTEXT_CLASSES"
$compiler -encoding UTF-8 -cp "$cp" -d "$out" "$here/EditableScene3DInfo.java" "$here/EditableScene3DRoute.java" "$here/EditableScene3DHostRouteTest.java"
mkdir "$out/fixtures"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$D224_COMBINED" -cp "$out:$cp" io.opencore.voxelpreview.EditableScene3DHostRouteTest "$out/fixtures"
