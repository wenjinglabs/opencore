#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified rustc}" "${NDK_LLVM:?verified NDK llvm}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
scratch="$(mktemp -d "$out/source.XXXXXXXX")";gen="$scratch/generated"
python3 "$here/prepare.py" "$gen"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-type staticlib --crate-name scene3_preview "$gen/lib.rs" -o "$out/libscene3.a"
python3 - "$here" "$out" <<'PY'
import re,sys
from pathlib import Path
h=Path(sys.argv[1]);out=Path(sys.argv[2])
names=re.findall(r'\bJ\((nativeScene\w+)\)',(h/'native/jni.c').read_text());assert len(names)==18 and len(set(names))==18
(out/'export.map').write_text('{ global:\n'+''.join(' Java_io_opencore_voxelpreview_OriginalScene3DPreview_'+name+';\n'for name in names)+' local: *; };\n')
PY
"$NDK_LLVM/aarch64-linux-android29-clang" -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared "$here/native/jni.c" "$out/libscene3.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$out/export.map" -o "$out/libscene3preview.so"
"$NDK_LLVM/llvm-strip" --strip-unneeded "$out/libscene3preview.so"
"$NDK_LLVM/llvm-readelf" -h -l -d --dyn-syms "$out/libscene3preview.so" > "$out/elf.txt"
"$NDK_LLVM/llvm-nm" --dynamic --defined-only "$out/libscene3preview.so" > "$out/exports.txt"
python3 - "$out" <<'PY'
import re,sys,hashlib
from pathlib import Path
p=Path(sys.argv[1]);expected=set(re.findall(r'\b(Java_\w+);',(p/'export.map').read_text()))
actual={line.split()[-1]for line in (p/'exports.txt').read_text().splitlines()}
assert actual==expected and len(actual)==18,(actual-expected,expected-actual)
elf=(p/'elf.txt').read_text();loads=re.findall(r'^\s+LOAD\s+.*',elf,re.M)
assert len(loads)==4 and all(v.endswith('0x4000')for v in loads) and 'AArch64' in elf
assert 'glBlitFramebuffer' in elf and 'scene3_test_' not in elf
b=(p/'libscene3preview.so').read_bytes();print(f'PASS ARM64 API29 isolated source-only JNI DSO exact18 exports, 4x16KiB PT_LOAD, actual GLES blit, no test hooks in ABI, bytes={len(b)} sha256={hashlib.sha256(b).hexdigest()}')
PY
