#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
host=${HOST_JNI_DIR:?point to actual frozen scene3 host build with classes and library}
test -d "$host/classes"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -cp "$host/classes" -d "$out" "$here/"*.java
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
java -Xcheck:jni -Djava.library.path="$host" -cp "$out:$host/classes" io.opencore.voxelpreview.Scene3DRouteHostTest
if [ "${FULL:-0}" = 1 ]; then
  python3 - "$here/../original-scene-jni-3d/tests/io/opencore/voxelpreview/Scene3DHostTest.java" "$out/Scene3DHostTest.java" <<'PY'
from pathlib import Path
import sys
t=Path(sys.argv[1]).read_text()
old='long[] v=nativeSceneInfo(s);ok(v!=null&&v.length==112&&v[0]==1&&v[1]==s,"immutable report");'
assert t.count(old)==1
Path(sys.argv[2]).write_text(t.replace(old,old+'if(Scene3DInfo.checked(v,s)==null)throw new AssertionError("strict parser refused actual native snapshot");'))
PY
  $compiler -encoding UTF-8 -cp "$out:$host/classes" -d "$out" "$out/Scene3DHostTest.java"
  java -Xcheck:jni -Djava.library.path="$host" -cp "$out:$host/classes" io.opencore.voxelpreview.Scene3DHostTest
fi
