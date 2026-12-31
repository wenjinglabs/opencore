#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null;then compiler=javac;else compiler='java -m jdk.compiler/com.sun.tools.javac.Main';fi
$compiler -encoding UTF-8 -d "$out" "$here/EditableScene3DInfo.java" "$here/EditableScene3DInfoTest.java" "$here/EditableScene3DTraceTest.java" "$here/EditableScene3DRoute.java" "$here/EditableScene3DRouteTest.java"
java -cp "$out" io.opencore.voxelpreview.EditableScene3DInfoTest
java -cp "$out" io.opencore.voxelpreview.EditableScene3DRouteTest
if [ -n "${D224_TRACE:-}" ]; then
  python3 -B - "$D224_TRACE" > "$out/trace.tsv" <<'PYTRACE'
import json,sys,re
for line in open(sys.argv[1]):
 d=json.loads(line);assert set(d)=={'name','v'} and re.fullmatch(r'[a-z0-9_]+',d['name'])
 assert len(d['v'])==224 and all(type(x)==int and -(1<<63)<=x<(1<<63) for x in d['v'])
 print(d['name'],*d['v'])
PYTRACE
  java -cp "$out" io.opencore.voxelpreview.EditableScene3DTraceTest "$out/trace.tsv"
fi
