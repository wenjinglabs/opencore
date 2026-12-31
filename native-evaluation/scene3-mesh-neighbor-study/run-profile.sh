#!/usr/bin/env bash
# Profile-only instrumented F256 source; exact GL/receipt/pixel trace outside timing.
set -euo pipefail
h=$(cd "$(dirname "$0")"&&pwd);p="$h/../scene3-transient-upload-study";: "${JAVAC:?verified javac}"
[[ $# == 3 ]]||{ echo 'usage: run-profile.sh EXACT_025_HOST_PROOF INSTRUMENTED_HOST OUT' >&2;exit 2;}
host=$(realpath "$1");libs=$(realpath "$2");out=$(realpath -m "$3");[[ ! -e "$out" ]];mkdir -m700 "$out";mkdir "$out/classes" "$out/private"
python3 - "$p" "$out" <<'PY'
from pathlib import Path
import hashlib,sys
p,out=map(Path,sys.argv[1:]);pins={'ProfileActualFinite.java':'adf710d368d287410164e60fa915d047a7ddb4f5a1993438ea3e33962f69d072','RenderTrace.java':'5378c0bb1db2736e6ddde1591cd00cf571badd7344b0e82451ad3ae25a01b91f','trace-gl.c':'75bfa58a998cbe16c6882056af9301ecddc5b464b4808e663e2fdeb878d3cb83'}
for f,h in pins.items():assert hashlib.sha256((p/f).read_bytes()).hexdigest()==h
s=(p/'ProfileActualFinite.java').read_text();s=s.replace('public final class ProfileActualFinite','public final class MeshProfileActualFinite',1)
a='long[] v=info(s);ok(RenderTrace.start());int rc=nativeFinite3DDraw(s,g,v[6],v[133],v[135],v[151]);long[] c=RenderTrace.stop();eq(rc,0);';assert s.count(a)==1
s=s.replace(a,'long[] v=info(s);ok(RenderTrace.start());System.err.println("FRAME_BEGIN,"+profile+","+label);int rc=nativeFinite3DDraw(s,g,v[6],v[133],v[135],v[151]);System.err.println("FRAME_END,"+profile+","+label);long[] c=RenderTrace.stop();eq(rc,0);')
(out/'MeshProfileActualFinite.java').write_text(s)
PY
include="$host/old100/include";[[ "$(sha256sum "$include/jni.h"|cut -d' ' -f1)" == 5df9074457c041b372f2c68ff646d6e8600cd673a223885e8df21c44c94ec667 ]]
cc -O2 -fPIC -shared -Wall -Wextra -Werror -I "$include" "$p/trace-gl.c" -ldl -lpthread -Wl,--no-as-needed -l:libGLESv2.so.2 -o "$out/librendertrace.so"
"$JAVAC" -encoding UTF-8 -cp "$host/old100/classes" -d "$out/classes" "$p/RenderTrace.java" "$out/MeshProfileActualFinite.java"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true LD_PRELOAD="$out/librendertrace.so" java -Xcheck:jni -ea -Djava.library.path="$out:$libs:$host/old100" -cp "$out/classes:$host/old100/classes" io.opencore.voxelpreview.MeshProfileActualFinite "$out/private" > "$out/gltrace.csv" 2> "$out/profile.log"
cmp "$out/gltrace.csv" "$p/results/baseline-profile.csv"
python3 "$h/summarize-profile.py" "$out/profile.log" "$out/gltrace.csv" "$out/mesh-profile.csv"
