#!/usr/bin/env bash
# Finish-only relink of independently built separate-B archives. This
# checks bytes, not their provenance; run build-separate-B.sh from empty
# scratch for independent compile evidence.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../../.."&&pwd)"
: "${NDK:?verified NDK r27c}"
[[ $# == 2 ]] || { echo 'usage: finish-separate-B.sh ARM_PROOF SEPARATE_B_PROOF' >&2;exit 2; }
prior="$(realpath "$1")";out="$(realpath "$2")";src="$out/source";dest="$out/arm"
case "$out/" in "$repo/"*)echo 'external scratch only';exit 2;;esac
[[ ! -e "$dest/libvoxelpreview.so" ]]
[[ "$(sha256sum "$prior/separate/libvoxelpreview.so"|cut -d' ' -f1)" == 8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643 ]]
cmp "$src/source-closure.sha256" "$h/results/separate-source-331.sha256"
cmp "$prior/common-B-source/source-closure.sha256" "$h/results/common-source-331.sha256"
python3 - "$src" "$prior/common-B-source" <<'PY'
from pathlib import Path
import hashlib,sys
a,b=map(Path,sys.argv[1:])
def check(root):
 rows={}
 for line in (root/'source-closure.sha256').read_text().splitlines():
  d,n=line.split(maxsplit=1);assert hashlib.sha256((root/n).read_bytes()).hexdigest()==d;rows[n]=d
 actual={str(p.relative_to(root)) for p in (root/'native-evaluation').rglob('*') if p.is_file()}
 assert actual==set(rows)
 return rows
x,y=check(a),check(b);assert x.keys()==y.keys() and len(x)==331
# Between separate and common only the staged builder differs; both
# deliberately expose the exact same 126-name export map.
assert {n for n in x if x[n]!=y[n]}=={'native-evaluation/voxel-opt/native/build.sh'}
PY
for f in libvoxelpreview.a libstreaming_preview.a libeditable_streaming.a libscene3_preview.a;do
 hash=$(awk -v n="arm/$f" '$2==n{print $1}' "$h/results/old-stage-artifacts.sha256")
 [[ -n "$hash" && "$(sha256sum "$prior/common-B/$f"|cut -d' ' -f1)" == "$hash" ]]
done
cmp "$dest/libeditable_scene3d.a" "$prior/separate/libeditable_scene3d.a"
cmp "$dest/libfinite_scene3d.a" "$prior/separate/libfinite_scene3d.a"
native="$src/native-evaluation/voxel-opt/native";streaming="$native/../../streaming-android-preview/native";edit="$native/../../streaming-editable-android/native";scene="$native/../../original-scene-present-jni-3d";edit3="$native/../../multi-y-editable-jni";finite="$native/../../multi-y-finite-jni"
tmp="$(mktemp -d "$dest/relink.XXXXXXXX")";trap 'rm -rf "$tmp"' EXIT
ro="$tmp/generated";python3 -B "$scene/prepare.py" "$ro"
f="$tmp/finite/generated";mkdir "$tmp/finite";python3 -B "$finite/prepare.py" "$f"
llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
"$llvm/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fPIC -O2 -shared "-ffile-prefix-map=$src=/OpenCore" "-ffile-prefix-map=$dest=/OpenCoreBuild" "$native/jni.c" "$streaming/jni.c" "$edit/jni.c" "-ffile-prefix-map=$ro=/OpenCoreScene3" "$ro/jni.c" "$edit3/native/jni.c" "-ffile-prefix-map=$f=/OpenCoreFinite3" "$f/jni.c" "$prior/common-B/libvoxelpreview.a" "$prior/common-B/libstreaming_preview.a" "$prior/common-B/libeditable_streaming.a" "$prior/common-B/libscene3_preview.a" "$dest/libeditable_scene3d.a" "$dest/libfinite_scene3d.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$native/exports.map" -o "$dest/libvoxelpreview.so"
"$llvm/llvm-strip" --strip-unneeded "$dest/libvoxelpreview.so"
cmp "$dest/libvoxelpreview.so" "$prior/separate/libvoxelpreview.so"
(cd "$src" && sha256sum -c source-closure.sha256 >/dev/null)
sha256sum "$dest/libvoxelpreview.so"
echo 'PASS separate independent B relink: verified independent old four common-B source archives exact, independent D224/F256 archives exact and full JNI link byte-identical'
