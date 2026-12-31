#!/usr/bin/env bash
# Combined ONLY prior RO22 + D22426 + F25626 scoped normal ARM ABI study.
# Not a full production APK/old126 library.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";ne="$(realpath "$h/..")";root="$(realpath "$ne/..")"
: "${RUSTC:?}" "${NDK_LLVM:?}"
out="$(realpath -m "${1:?new isolated root}")";mkdir -p "$out"
arm="${2:?A or B}";d="$out/$arm";mkdir "$d"
ro="$d/ro/generated";ed="$d/ed/generated";fi="$d/fi/generated"
mkdir "$d/ro" "$d/ed" "$d/fi"
python3 "$h/prepare.py" "$ro" readonly "$arm"
python3 "$h/prepare.py" "$ed" editable "$arm"
python3 "$h/prepare.py" "$fi" finite "$arm"
flags=(--edition=2024 -O -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android "--remap-path-prefix=$root=/OpenCore")
"$RUSTC" "${flags[@]}" "--remap-path-prefix=$ro=/SceneRO" --crate-name scene3_preview --crate-type staticlib "$ro/lib.rs" -o "$d/ro.a"
"$RUSTC" "${flags[@]}" "--remap-path-prefix=$ed=/SceneED" --crate-name editable_scene3d --crate-type staticlib "$ed/lib.rs" -o "$d/ed.a"
"$RUSTC" "${flags[@]}" "--remap-path-prefix=$fi=/SceneFI" --crate-name finite_scene3d --crate-type staticlib "$fi/lib.rs" -o "$d/fi.a"
edc="$ne/multi-y-editable-jni/native/jni.c"
python3 - "$ro/jni.c" "$edc" "$fi/jni.c" "$d" <<'PY'
from pathlib import Path
import re,sys
ro,ed,fi,d=map(Path,sys.argv[1:])
ns=[]
for p,h,c,n in [(ro,'nativeScene','OriginalScene3DPreview',22),(ed,'nativeEditable3D','EditableScene3DPreview',26),(fi,'nativeFinite3D','FiniteScene3DPreview',26)]:
 a=re.findall(r'\bJ\(('+h+r'\w+)\)',p.read_text());assert len(a)==len(set(a))==n
 ns+=['Java_io_opencore_voxelpreview_'+c+'_'+x for x in a]
assert len(ns)==len(set(ns))==74
(d/'exports.map').write_text('{ global:\n'+''.join(x+';\n'for x in ns)+'local: *;};\n')
PY
"$NDK_LLVM/aarch64-linux-android29-clang" -Wall -Wextra -Werror -O2 -fPIC -shared "-ffile-prefix-map=$ro=/SceneRO" "-ffile-prefix-map=$fi=/SceneFI" "-ffile-prefix-map=$root=/OpenCore" "$ro/jni.c" "$edc" "$fi/jni.c" "$d/ro.a" "$d/ed.a" "$d/fi.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$d/exports.map" -o "$d/libresidentproof.so"
"$NDK_LLVM/llvm-strip" --strip-unneeded "$d/libresidentproof.so"
"$NDK_LLVM/llvm-readelf" -h -l -d -S -W "$d/libresidentproof.so" > "$d/elf.txt"
"$NDK_LLVM/llvm-nm" --dynamic --defined-only "$d/libresidentproof.so" > "$d/exports.txt"
"$NDK_LLVM/llvm-size" -A "$d/libresidentproof.so" > "$d/size.txt"
python3 - "$d" <<'PY'
from pathlib import Path
import re,sys,hashlib
d=Path(sys.argv[1]);s=(d/'elf.txt').read_text();a={l.split()[-1]for l in(d/'exports.txt').read_text().splitlines()};b=set(re.findall(r'\b(Java_\w+);',(d/'exports.map').read_text()));assert a==b and len(a)==74
loads=re.findall(r'^\s+LOAD\s+.*',s,re.M);assert len(loads)==4 and all(x.endswith('0x4000')for x in loads)
assert 'AArch64'in s and 'TEXTREL'not in s and re.search(r'GNU_STACK.*\bRW\b',s)
assert set(re.findall(r'Shared library: \[([^]]+)\]',s))=={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'}
p=(d/'libresidentproof.so').read_bytes();print('PASS actual isolated normal ARM64 API29 74 scoped JNI 4x16KiB six deps NX',len(p),'bytes SHA256='+hashlib.sha256(p).hexdigest())
PY
