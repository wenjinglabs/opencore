#!/usr/bin/env bash
# Exact selected isolated finite binder A/F; P host counts only.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?locked rustc}" "${NDK_LLVM:?verified NDK bin}" "${JAVAC:?verified javac}"
[[ $# == 3 ]]||{ echo "Usage: build.sh generated_stage A|F|P host|arm" >&2;exit 2;}
root="$(realpath "$1")";v="$2";mode="$3";g="$root/$v/generated";out="$root/$v/$mode";mkdir -p "$out"
[[ "$v" == A || "$v" == F || "$v" == P ]] && [[ "$mode" == host || "$mode" == arm ]]
flags=(--edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --crate-type staticlib --crate-name finite_scene3d)
if [[ "$mode" == host ]];then
 mkdir -p "$out/jni-include" "$out/classes"
 cp "$NDK_LLVM/../sysroot/usr/include/jni.h" "$out/jni-include/jni.h"
 "$RUSTC" "${flags[@]}" --cfg scene_edit_jni_test --cfg service_fault "$g/lib.rs" -o "$out/libfinite_scene3d.a"
 extra=();if [[ "$v" == P ]];then extra=("$h/profile_jni.c");fi
 cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -DEDIT3_HOST_TEST -I"$out/jni-include" "$g/jni.c" "$g/tests/egl.c" "${extra[@]}" "$out/libfinite_scene3d.a" -Wl,--no-undefined,--exclude-libs,ALL -l:libEGL.so.1 -l:libGLESv2.so.2 -ldl -lpthread -lm -o "$out/libfinite3d.so"
 tests="$root/source/native-evaluation/multi-y-finite-jni/tests/io/opencore/voxelpreview"
 "$JAVAC" -d "$out/classes" "$g/tests/Context.java" "$g/tests/FiniteScene3DPreview.java" "$g/tests/FiniteScene3DHostEgl.java" "$g/tests/FiniteScene3DInfo.java" "$tests/Finite3DHostTest.java" "$tests/ReviewerFiniteProfiles.java" "$h/AuthorityProfile.java" "$h/AuthorityJniBench.java"
 python3 - "$g" "$out" "$v" <<'PY'
import sys,re,subprocess,hashlib
from pathlib import Path
g,o=map(Path,sys.argv[1:3]);v=sys.argv[3]
ex={x.split()[-1]for x in subprocess.check_output(['nm','-D','--defined-only',str(o/'libfinite3d.so')],text=True).splitlines()if x.split() and x.split()[-1].startswith('Java_')}
n=set(re.findall(r'\bJ\((nativeFinite3D\w+)\)',(g/'jni.c').read_text()));assert len(n)==26
expected={'Java_io_opencore_voxelpreview_FiniteScene3DPreview_'+x for x in n}|{'Java_io_opencore_voxelpreview_FiniteScene3DHostEgl_'+x for x in ('create','bind','destroy','rawEglError','inject','snapshot')}
if v=='P':expected|={'Java_io_opencore_voxelpreview_AuthorityProfile_'+x for x in ('start','stop')}
assert ex==expected,(sorted(ex-expected),sorted(expected-ex))
data=(o/'libfinite3d.so').read_bytes();print(f'PASS {v} actual host exact26 JNI + {len(expected)-26} test-only helpers, {len(data)}B SHA {hashlib.sha256(data).hexdigest()}')
PY
else
 [[ "$v" != P ]]
 "$RUSTC" "${flags[@]}" --target aarch64-linux-android "$g/lib.rs" -o "$out/libfinite_scene3d.a"
 python3 - "$g" "$out" <<'PY'
from pathlib import Path
import re,sys
g,p=map(Path,sys.argv[1:]);n=re.findall(r'\bJ\((nativeFinite3D\w+)\)',(g/'jni.c').read_text());assert len(set(n))==len(n)==26
(p/'exports.map').write_text('{ global:\n'+''.join(' Java_io_opencore_voxelpreview_FiniteScene3DPreview_'+x+';\n'for x in n)+' local: *; };\n')
PY
 "$NDK_LLVM/aarch64-linux-android29-clang" -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared "$g/jni.c" "$out/libfinite_scene3d.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$out/exports.map" -o "$out/libfinite3d.so"
 "$NDK_LLVM/llvm-strip" --strip-unneeded "$out/libfinite3d.so"
 "$NDK_LLVM/llvm-readelf" -h -l -d --dyn-syms "$out/libfinite3d.so" >"$out/elf.txt"
 "$NDK_LLVM/llvm-nm" --dynamic --defined-only "$out/libfinite3d.so" >"$out/exports.txt"
 python3 - "$out" "$v" <<'PY'
from pathlib import Path
import hashlib,re,sys
p=Path(sys.argv[1]);v=sys.argv[2];expect=set(re.findall(r'\b(Java_\w+);',(p/'exports.map').read_text()));actual={x.split()[-1]for x in(p/'exports.txt').read_text().splitlines()}
assert expect==actual and len(actual)==26
s=(p/'elf.txt').read_text();loads=re.findall(r'^\s+LOAD\s+.*',s,re.M)
assert len(loads)==4 and all(x.endswith('0x4000')for x in loads)
assert 'AArch64' in s and all(x in s for x in ('eglSwapBuffers','glBlitFramebuffer','fsync','openat','flock','renameat','syscall')) and 'fs3_test_' not in s and 'fs3_auth_profile' not in s and 'TEXTREL' not in s
d=(p/'libfinite3d.so').read_bytes();print(f'PASS {v} exact26 isolated selected F256 Android ARM64 API29 DSO 4x16KiB LOAD, {len(d)}B SHA {hashlib.sha256(d).hexdigest()}')
PY
fi
