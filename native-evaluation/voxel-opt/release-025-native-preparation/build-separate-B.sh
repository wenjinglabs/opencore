#!/usr/bin/env bash
# Optional independent separate fallback if common CPU/tail is not robust.
# Four legacy archives rebuilt independently by Common B from identical
# native source leaves (only staged builder and map differ); recompile the
# two isolated D224/F256 units and actual C relink from another fresh stage.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../../.."&&pwd)"
: "${RUSTC:?verified rustc}" "${NDK:?verified NDK}"
[[ $# == 3 ]] || { echo 'usage: build-separate-B.sh EXACT_024_CORE_EXTRACT ARM_PROOF OUT' >&2;exit 2; }
core="$(realpath "$1")";prior="$(realpath "$2")";out="$(realpath -m "$3")";mkdir -p "$out"
[[ -z "$(ls -A "$out")" ]] || { echo 'empty scratch only';exit 2; }
case "$out/" in "$repo/"*)echo 'external scratch only';exit 2;;esac
[[ "$(sha256sum "$prior/separate/libvoxelpreview.so"|cut -d' ' -f1)" == 8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643 ]]
src="$out/source";python3 -B "$h/prepare.py" "$core/source" "$src" separate
cmp "$src/source-closure.sha256" "$h/results/separate-source-331.sha256"
cmp "$prior/common-B-source/source-closure.sha256" "$h/results/common-source-331.sha256"
native="$src/native-evaluation/voxel-opt/native";streaming="$native/../../streaming-android-preview/native";edit="$native/../../streaming-editable-android/native";scene="$native/../../original-scene-present-jni-3d";edit3="$native/../../multi-y-editable-jni";finite="$native/../../multi-y-finite-jni"
dest="$out/arm";mkdir "$dest";tmp="$(mktemp -d "$dest/scene3.XXXXXXXX")";trap 'rm -rf "$tmp"' EXIT
ro="$tmp/generated";python3 -B "$scene/prepare.py" "$ro"
d="$tmp/edit3-generated";python3 -B "$edit3/prepare.py" "$d"
f="$tmp/finite/generated";mkdir "$tmp/finite";python3 -B "$finite/prepare.py" "$f"
remap=("--remap-path-prefix=$src=/OpenCore" "--remap-path-prefix=$dest=/OpenCoreBuild")
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-type staticlib)
"$RUSTC" "${remap[@]}" "--remap-path-prefix=$d=/OpenCoreEdit3" "${flags[@]}" --crate-name editable_scene3d "$d/lib.rs" -o "$dest/libeditable_scene3d.a"
"$RUSTC" "${remap[@]}" "--remap-path-prefix=$f=/OpenCoreFinite3" "${flags[@]}" --crate-name finite_scene3d "$f/lib.rs" -o "$dest/libfinite_scene3d.a"
cmp "$dest/libeditable_scene3d.a" "$prior/separate/libeditable_scene3d.a"
cmp "$dest/libfinite_scene3d.a" "$prior/separate/libfinite_scene3d.a"
# Exact common-B actual source set proven. Old four independent rebuilds
# must already exist and match old signed-release canonical archive pins.
python3 - "$src" "$prior/common-B-source" <<'PY'
from pathlib import Path
import hashlib,sys
a,b=map(Path,sys.argv[1:])
def check(root):
 rows={}
 for line in (root/'source-closure.sha256').read_text().splitlines():
  d,n=line.split(maxsplit=1);assert hashlib.sha256((root/n).read_bytes()).hexdigest()==d;rows[n]=d
 return rows
x,y=check(a),check(b);assert x.keys()==y.keys() and len(x)==331
assert {n for n in x if x[n]!=y[n]}=={'native-evaluation/voxel-opt/native/build.sh','native-evaluation/voxel-opt/native/exports.map'}
PY
for f in libvoxelpreview.a libstreaming_preview.a libeditable_streaming.a libscene3_preview.a;do
 hash=$(awk -v n="arm/$f" '$2==n{print $1}' "$h/results/old-stage-artifacts.sha256")
 [[ -n "$hash" && "$(sha256sum "$prior/common-B/$f"|cut -d' ' -f1)" == "$hash" ]]
done
llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
"$llvm/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fPIC -O2 -shared "-ffile-prefix-map=$src=/OpenCore" "-ffile-prefix-map=$dest=/OpenCoreBuild" "$native/jni.c" "$streaming/jni.c" "$edit/jni.c" "-ffile-prefix-map=$ro=/OpenCoreScene3" "$ro/jni.c" "$edit3/native/jni.c" "-ffile-prefix-map=$f=/OpenCoreFinite3" "$f/jni.c" "$prior/common-B/libvoxelpreview.a" "$prior/common-B/libstreaming_preview.a" "$prior/common-B/libeditable_streaming.a" "$prior/common-B/libscene3_preview.a" "$dest/libeditable_scene3d.a" "$dest/libfinite_scene3d.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$native/exports.map" -o "$dest/libvoxelpreview.so"
"$llvm/llvm-strip" --strip-unneeded "$dest/libvoxelpreview.so"
cmp "$dest/libvoxelpreview.so" "$prior/separate/libvoxelpreview.so"
(cd "$src" && sha256sum -c source-closure.sha256 >/dev/null)
sha256sum "$dest/libvoxelpreview.so"
echo 'PASS separate independent B: independent old four common-B source archives exact, independent D224/F256 rebuild and full JNI link byte-identical'
