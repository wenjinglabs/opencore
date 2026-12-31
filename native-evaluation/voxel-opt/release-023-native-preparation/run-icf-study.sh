#!/usr/bin/env bash
# Re-link same canonical objects; safe ICF size study only, never signs/installs.
set -euo pipefail
[[ $# == 3 ]] || { echo "usage: $0 PATCHED_SOURCE_TREE CANONICAL_A_OUT NEW_OUT" >&2; exit 2; }
: "${NDK:?verified NDK r27c root}"
stage="$(realpath "$1")"; o="$(realpath "$2")"; parent="$(realpath "$(dirname "$3")")"; out="$parent/$(basename "$3")"
case "$out/" in "$stage/"*|"$o/"*) echo 'output must be outside inputs' >&2; exit 2;; esac
pin=8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1
[[ "$(sha256sum "$o/libvoxelpreview.so" | cut -d' ' -f1)" == "$pin" ]]
(umask 077; mkdir "$out")
n="$stage/native-evaluation/voxel-opt/native"; scene="$stage/native-evaluation/original-scene-present-jni-3d"; scene_gen="$out/scene"
python3 "$scene/prepare.py" "$scene_gen" >"$out/prepare.log"
llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
streaming="$stage/native-evaluation/streaming-android-preview/native"; editable="$stage/native-evaluation/streaming-editable-android/native"; edit3="$stage/native-evaluation/multi-y-editable-jni"
for mode in none safe; do
 "$llvm/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fPIC -O2 -shared "-ffile-prefix-map=$stage=/OpenCore" "-ffile-prefix-map=$out=/OpenCoreBuild" "$n/jni.c" "$streaming/jni.c" "$editable/jni.c" "-ffile-prefix-map=$scene_gen=/OpenCoreScene3" "$scene_gen/jni.c" "$edit3/native/jni.c" "$o/libvoxelpreview.a" "$o/libstreaming_preview.a" "$o/libeditable_streaming.a" "$o/libscene3_preview.a" "$o/libeditable_scene3d.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$n/exports.map","--icf=$mode",--print-icf-sections -o "$out/$mode.so" >"$out/$mode-link.log" 2>&1
 "$llvm/llvm-strip" --strip-unneeded "$out/$mode.so"
 "$llvm/llvm-readelf" -h -l -d --dyn-syms "$out/$mode.so" >"$out/$mode.elf.txt"
 "$llvm/llvm-nm" --dynamic --defined-only "$out/$mode.so" >"$out/$mode.exports.txt"
done
cmp "$out/none.so" "$o/libvoxelpreview.so"
cmp "$out/none.so" "$out/safe.so"
[[ ! -s "$out/none-link.log" && ! -s "$out/safe-link.log" ]]
printf 'PASS canonical baseline, safe ICF byte-identical, no fold log; file bytes=%s SHA256=%s\n' "$(stat -c %s "$out/safe.so")" "$pin"
