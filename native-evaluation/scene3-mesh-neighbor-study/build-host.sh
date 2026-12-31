#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../.."&&pwd)";: "${RUSTC:?verified rustc}"
[[ $# == 4 && ( "$4" == profile || "$4" == candidate ) ]]||{ echo 'usage: build-host.sh FINAL_CORE_EXTRACT/source EXACT_025_HOST_PROOF OUT profile|candidate' >&2;exit 2;}
src="$(realpath "$1")";host="$(realpath "$2")";out="$(realpath -m "$3")";mode="$4"
[[ ! -e "$out" && "$out" != "$repo/"* ]];mkdir -m700 "$out"
ne="$src/native-evaluation";native="$ne/voxel-opt/native";old="$host/old100";qa="$repo/native-evaluation"
[[ "$(sha256sum "$h/../scene3-transient-upload-study/results/host-inputs.sha256"|cut -d' ' -f1)" == 9d46a08aaffd14501d472bbe2a9590323168cdfafa3e6295ff8da7d12863f283 ]]
(cd "$host";sha256sum -c "$h/../scene3-transient-upload-study/results/host-inputs.sha256" >/dev/null)
(cd "$repo";sha256sum -c "$qa/voxel-opt/release-025-native-preparation/results/host-test-source.sha256" >/dev/null)
python3 -B "$h/prepare.py" "$src" "$out/route" "$mode"
d="$out/route/d224/generated";f="$out/route/f256/generated";ro="$out/readonly"
python3 -B "$ne/original-scene-present-jni-3d/prepare.py" "$ro"
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --cfg scene_edit_jni_test --cfg service_fault)
if [[ "$mode" == profile ]];then
 d_archive="$old/libeditable_scene3d.a"
 [[ "$(sha256sum "$d_archive"|cut -d' ' -f1)" == eea5757bb2b26076b5312b9a3839c82e79215bb32fbb51b1748e3cc7999e0cfe ]]
else
 "$RUSTC" "${flags[@]}" --crate-name editable_scene3d --crate-type staticlib "$d/lib.rs" -o "$out/libeditable_scene3d.a"
 d_archive="$out/libeditable_scene3d.a"
fi
"$RUSTC" "${flags[@]}" --crate-name finite_scene3d --crate-type staticlib "$f/lib.rs" -o "$out/libfinite_scene3d.a"
cc -Wall -Wextra -Werror -O2 -fPIC -shared -DSCENE_HOST_TEST -DEDIT3_HOST_TEST -I "$old/include" \
 "$native/jni.c" "$ne/streaming-android-preview/native/jni.c" "$ne/streaming-editable-android/native/jni.c" "$ro/jni.c" "$qa/original-scene-jni-3d/tests/host-egl.c" "$qa/original-scene-present-jni-3d/tests/present-egl.c" \
 "$ne/multi-y-editable-jni/native/jni.c" "$ne/multi-y-editable-jni/tests/egl.c" "$f/jni.c" "$f/tests/egl.c" \
 "$old/libvoxelpreview.a" "$old/libstreaming_preview.a" "$old/libeditable_streaming.a" "$old/libscene3_preview.a" "$d_archive" "$out/libfinite_scene3d.a" \
 -l:libGLESv2.so.2 -l:libEGL.so.1 -ldl -lm -lpthread "-Wl,--no-undefined,--gc-sections,--version-script=$host/full-host.map" -o "$out/libvoxelpreview.so"
python3 - "$host/full-host.map" "$out/libvoxelpreview.so" <<'PY'
import re,sys,subprocess
from pathlib import Path
a=set(re.findall(r'\b(Java_\w+);',Path(sys.argv[1]).read_text()));b={l.split()[-1]for l in subprocess.check_output(['nm','-D','--defined-only',sys.argv[2]],text=True).splitlines()}
assert a==b and len(a)==153
print('PASS actual candidate one DSO exact126 JNI +27 host-only helpers')
PY
sha256sum "$out/libvoxelpreview.so"
