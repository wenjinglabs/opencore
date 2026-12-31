#!/usr/bin/env bash
# A/B standalone combined48 normal JNI link, not old100 production DSO.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";: "${RUSTC:?}" "${NDK_LLVM:?}"
root="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
python3 "$h/prepare.py" "$root" "$out/gen"
edc="$root/native-evaluation/multi-y-editable-jni/native/jni.c"
for arm in A B;do
 d="$out/$arm";mkdir "$d"
 ro="$out/gen/readonly";ed="$out/gen/edit3";if [[ "$arm" = B ]];then ro="$ro-B";ed="$ed-B";fi
 flags=(--edition=2024 -O -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android "--remap-path-prefix=$root=/OpenCore")
 "$RUSTC" "${flags[@]}" "--remap-path-prefix=$ro=/SceneRO" --crate-name scene3_preview --crate-type staticlib "$ro/lib.rs" -o "$d/ro.a"
 "$RUSTC" "${flags[@]}" "--remap-path-prefix=$ed=/SceneED" --crate-name editable_scene3d --crate-type staticlib "$ed/lib.rs" -o "$d/ed.a"
 python3 - "$ro/jni.c" "$edc" "$d" <<'PY'
from pathlib import Path
import re,sys
ro,ed,d=map(Path,sys.argv[1:]);a=re.findall(r'\bJ\((nativeScene\w+)\)',ro.read_text());b=re.findall(r'\bJ\((nativeEditable3D\w+)\)',ed.read_text());assert len(a)==len(set(a))==22 and len(b)==len(set(b))==26
ns=['Java_io_opencore_voxelpreview_OriginalScene3DPreview_'+x for x in a]+['Java_io_opencore_voxelpreview_EditableScene3DPreview_'+x for x in b]
(d/'exports.map').write_text('{global:\n' + ''.join(x+';\n'for x in ns)+'local: *;};\n')
PY
 "$NDK_LLVM/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fPIC -O2 -shared "-ffile-prefix-map=$ro=/SceneRO" "-ffile-prefix-map=$root=/OpenCore" "$ro/jni.c" "$edc" "$d/ro.a" "$d/ed.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$d/exports.map" -o "$d/libsceneproof.so"
 "$NDK_LLVM/llvm-strip" --strip-unneeded "$d/libsceneproof.so"
 "$NDK_LLVM/llvm-readelf" -h -l -d "$d/libsceneproof.so" >"$d/elf.txt"
 "$NDK_LLVM/llvm-nm" --dynamic --defined-only "$d/libsceneproof.so" >"$d/exports.txt"
done
python3 - "$out" <<'PY'
from pathlib import Path
import re,sys,hashlib
p=Path(sys.argv[1]);sizes=[]
for arm in ['A','B']:
 q=p/arm;s=(q/'elf.txt').read_text();actual={l.split()[-1]for l in(q/'exports.txt').read_text().splitlines()};want=set(re.findall(r'\b(Java_\w+);',(q/'exports.map').read_text()));assert actual==want and len(want)==48
 loads=re.findall(r'^\s+LOAD\s+.*',s,re.M);assert len(loads)==4 and all(x.endswith('0x4000')for x in loads)
 assert 'AArch64'in s and 'TEXTREL'not in s and re.search(r'GNU_STACK.*\bRW\b',s)
 assert set(re.findall(r'Shared library: \[([^]]+)\]',s))=={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'}
 b=(q/'libsceneproof.so').read_bytes();sizes.append(len(b));print('PASS',arm,'isolated actual ARM64 API29 48 scoped JNI 4x16KiB six deps NX',len(b),'bytes SHA256='+hashlib.sha256(b).hexdigest())
print('Candidate minus baseline DSO file bytes',sizes[1]-sizes[0])
PY
