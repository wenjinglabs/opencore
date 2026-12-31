#!/usr/bin/env bash
# Exact isolated F256 ABI from selected .25, no production DSO or APK.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified rustc}"
mode="$1";arm="$2";out="$3";mkdir -p "$out";out="$(realpath "$out")"
g="$out/generated";python3 "$h/prepare.py" "$g" finite "$arm"
frozen="$h/../multi-y-finite-jni"
if [[ "$mode" == "host" ]]; then
 : "${JAVAC:?verified javac}" "${JNI_INCLUDE:?verified host header}"
 "$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg scene_edit_jni_test --cfg service_fault --crate-type staticlib --crate-name finite_scene3d "$g/lib.rs" -o "$out/libfinite_scene3d.a"
 cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -DEDIT3_HOST_TEST -I"$JNI_INCLUDE" -I"$JNI_INCLUDE/linux" "$g/jni.c" "$g/tests/egl.c" "$out/libfinite_scene3d.a" -Wl,--no-undefined,--exclude-libs,ALL -l:libEGL.so.1 -l:libGLESv2.so.2 -ldl -lpthread -lm -o "$out/libfinite3d.so"
 mkdir -p "$out/classes"
 "$JAVAC" -d "$out/classes" "$g/tests/Context.java" "$g/tests/FiniteScene3DPreview.java" "$g/tests/FiniteScene3DHostEgl.java" "$frozen/tests/io/opencore/voxelpreview/Finite3DHostTest.java" "$frozen/tests/io/opencore/voxelpreview/ReviewerFiniteProfiles.java"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.Finite3DHostTest "$(mktemp -d "$out/fixtures.XXXXXXXX")"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.ReviewerFiniteProfiles "$(mktemp -d "$out/finite-profiles.XXXXXXXX")"
elif [[ "$mode" == "arm" ]]; then
 : "${NDK_LLVM:?verified NDK}"
 "$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-type staticlib --crate-name finite_scene3d "$g/lib.rs" -o "$out/libfinite_scene3d.a"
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
 python3 - "$out" <<'PY'
from pathlib import Path
import hashlib,re,sys
p=Path(sys.argv[1]);expect=set(re.findall(r'\b(Java_\w+);',(p/'exports.map').read_text()));actual={x.split()[-1]for x in(p/'exports.txt').read_text().splitlines()}
assert expect==actual and len(actual)==26
s=(p/'elf.txt').read_text();loads=re.findall(r'^\s+LOAD\s+.*',s,re.M)
assert len(loads)==4 and all(x.endswith('0x4000')for x in loads)
assert 'AArch64' in s and all(x in s for x in ('eglSwapBuffers','glBlitFramebuffer','fsync','openat','flock','renameat','syscall')) and 'fs3_test_' not in s and 'TEXTREL' not in s
stack=re.search(r'^\s+GNU_STACK\s+.*',s,re.M).group(0);assert re.search(r'\bRW\b',stack)
d=(p/'libfinite3d.so').read_bytes();print(f'PASS exact26 isolated NWP2 JNI ARM64 API29 DSO 4x16KiB LOAD/NX and actual pair-store/EGL/GLES imports {len(d)} bytes SHA256={hashlib.sha256(d).hexdigest()}')
PY
else exit 2; fi
