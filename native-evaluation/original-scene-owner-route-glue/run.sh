#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
host=${HOST_JNI_DIR:?actual combined scene host output classes + library}
test -d "$host/classes"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
base="$here/../original-scene-present-ui-3d"
owner="$here/../original-scene-android-egl-loop/EglOwnerLoop.java"
python3 - "$base" "$owner" <<'PY'
from pathlib import Path
import hashlib,sys
base=Path(sys.argv[1]);owner=Path(sys.argv[2])
pins={
 base/'Scene3DPresentInfo.java':'571969b18582d45e480612f9fdcf9cc20b6fcfeeda877636b6559caf1b9483ec',
 base/'Scene3DPresentJniAdapter.java':'40fcf2515c854828ddbf30a758c44872e800bffc3182b25764143dfe6c6e647a',
 base/'route.patch':'3db9343eadd64e58ecadae2557c1c02e275d46b1362cd60d68d95523ce2b42a1',
 base/'prepare.py':'b164cfdef341c08b32dfde80a177d928e6457bd12ebf1049a0c22b18756141b8',
 owner:'ac26d42b3a5f62dafb145ff13cf123a49f47c03587e033507a87c2f2ba4f818b',
}
for path,exact in pins.items():assert hashlib.sha256(path.read_bytes()).hexdigest()==exact,"pin mismatch "+str(path)
PY
mkdir "$out/source" "$out/classes"
python3 "$base/prepare.py" "$out/source"
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -cp "$host/classes" -d "$out/classes" "$out/source/Scene3DInfo.java" "$out/source/Scene3DPresentInfo.java" "$out/source/Scene3DRoute.java" "$out/source/Scene3DPresentJniAdapter.java" "$owner" "$here/"*.java
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$host" -cp "$out/classes:$host/classes" io.opencore.voxelpreview.Scene3DOwnerRouteHostTest
