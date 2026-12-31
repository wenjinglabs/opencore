#!/usr/bin/env bash
# Link exact wrappers and archives; P only includes the restored official
# Rust host profiler runtime because cc linking separate staticlib archives
# does not automatically add rustc's executable runtime dependency.
set -euo pipefail
h=$(cd "$(dirname "$0")"&&pwd);repo=$(cd "$h/../.."&&pwd);qa="$repo/native-evaluation";: "${RUSTC:?verified Rust1.97}"
[[ $# == 3 && ( "$3" == A || "$3" == P || "$3" == B ) ]]||{ echo 'usage: relink.sh STABLE_PREP EXACT_025_HOST_PROOF A|P|B' >&2;exit 2;}
root=$(realpath "$1");old=$(realpath "$2");mode="$3";out="$root/$mode";[[ -d "$out" && ! -e "$out/libvoxelpreview.so" && "$root" != "$repo/"* ]]
ne="$root/source/native-evaluation";native="$ne/voxel-opt/native";stream="$ne/streaming-android-preview";edit="$ne/streaming-editable-android";ro="$root/generated/readonly/generated";d="$root/generated/d224/generated";f="$root/generated/f256/generated"
runtime=()
if [[ "$mode" == P ]];then
 r="$($RUSTC --print target-libdir)/libprofiler_builtins-65f27e75a3a5820b.rlib"
 [[ "$(sha256sum "$r"|cut -d' ' -f1)" == 3e221e78974e171154ce90b9a6b942c8fe9fef68ce12b5c12036ab9e595aeb5a ]]
 runtime=(-Wl,-u,__llvm_profile_runtime "$r")
fi
(cd "$root";sha256sum -c generated.sha256 >/dev/null)
cc -Wall -Wextra -Werror -O2 -fPIC -shared -DSCENE_HOST_TEST -DEDIT3_HOST_TEST -I "$old/old100/include" \
 "$native/jni.c" "$stream/native/jni.c" "$edit/native/jni.c" "$ro/jni.c" "$qa/original-scene-jni-3d/tests/host-egl.c" "$qa/original-scene-present-jni-3d/tests/present-egl.c" "$ne/multi-y-editable-jni/native/jni.c" "$ne/multi-y-editable-jni/tests/egl.c" "$f/jni.c" "$f/tests/egl.c" \
 "$out/libvoxelpreview.a" "$out/libstreaming_preview.a" "$out/libeditable_streaming.a" "$out/libscene3_preview.a" "$out/libeditable_scene3d.a" "$out/libfinite_scene3d.a" \
 "${runtime[@]}" -l:libGLESv2.so.2 -l:libEGL.so.1 -ldl -lm -lpthread "-Wl,--no-undefined,--gc-sections,--version-script=$old/full-host.map" -o "$out/libvoxelpreview.so" 2>"$out/link-with-runtime-if-P.stderr"
python3 - "$old/full-host.map" "$out/libvoxelpreview.so" "$mode" <<'PY'
import re,sys,subprocess,hashlib
from pathlib import Path
p=Path(sys.argv[2]);expected=set(re.findall(r'\b(Java_\w+);',Path(sys.argv[1]).read_text()));actual={l.split()[-1]for l in subprocess.check_output(['nm','-D','--defined-only',str(p)],text=True).splitlines()};assert actual==expected and len(actual)==153
print('PASS',sys.argv[3],'exact126 selected JNI +27 host-only helpers',p.stat().st_size,hashlib.sha256(p.read_bytes()).hexdigest())
PY
(cd "$root";sha256sum -c generated.sha256 >/dev/null)
