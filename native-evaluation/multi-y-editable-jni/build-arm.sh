#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified rustc}" "${NDK_LLVM:?verified NDK llvm}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
tmp="$(mktemp -d "$out/source.XXXXXXXX")";g="$tmp/generated";python3 "$h/prepare.py" "$g"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-type staticlib --crate-name editable_scene3d "$g/lib.rs" -o "$out/libeditable_scene3d.a"
python3 - "$h" "$out" <<'PY'
from pathlib import Path
import re,sys
h,p=map(Path,sys.argv[1:]);n=re.findall(r'\bJ\((nativeEditable3D\w+)\)',(h/'native/jni.c').read_text());assert len(set(n))==len(n)==26
(p/'exports.map').write_text('{ global:\n'+''.join(' Java_io_opencore_voxelpreview_EditableScene3DPreview_'+x+';\n'for x in n)+' local: *; };\n')
PY
"$NDK_LLVM/aarch64-linux-android29-clang" -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared "$h/native/jni.c" "$out/libeditable_scene3d.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$out/exports.map" -o "$out/libeditable3d.so"
"$NDK_LLVM/llvm-strip" --strip-unneeded "$out/libeditable3d.so"
"$NDK_LLVM/llvm-readelf" -h -l -d --dyn-syms "$out/libeditable3d.so" >"$out/elf.txt"
"$NDK_LLVM/llvm-nm" --dynamic --defined-only "$out/libeditable3d.so" >"$out/exports.txt"
python3 - "$out" <<'PY'
from pathlib import Path
import hashlib,re,sys
p=Path(sys.argv[1]);expect=set(re.findall(r'\b(Java_\w+);',(p/'exports.map').read_text()));actual={x.split()[-1]for x in(p/'exports.txt').read_text().splitlines()}
assert expect==actual and len(actual)==26
s=(p/'elf.txt').read_text();loads=re.findall(r'^\s+LOAD\s+.*',s,re.M)
assert len(loads)==4 and all(x.endswith('0x4000')for x in loads)
assert 'AArch64' in s and all(x in s for x in ('eglSwapBuffers','glBlitFramebuffer','fsync','openat','flock','renameat','syscall')) and 'es3_test_' not in s
d=(p/'libeditable3d.so').read_bytes();print(f'PASS exact26 isolated SWD2 JNI ARM64 API29 DSO 4x16KiB loads and real store/EGL/GLES imports {len(d)} bytes SHA256={hashlib.sha256(d).hexdigest()}')
PY
