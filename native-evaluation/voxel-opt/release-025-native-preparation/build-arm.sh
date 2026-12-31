#!/usr/bin/env bash
# Actual .25 source-only link proof, old100 exact .24 baseline restored.
# Build separate full closure (old five exact), relink old100 shipped,
# compare common52 A (old four reused) and B (all331 source-built).
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified Rust1.97}" "${NDK:?verified NDK r27c}"
if [[ $# != 2 ]];then echo 'usage: build-arm.sh EXACT_024_CORE_EXTRACT OUT' >&2;exit 2;fi
core="$(realpath "$1")";out="$(realpath -m "$2")";mkdir -p "$out"
[[ -z "$(ls -A "$out")" ]] || { echo "empty scratch required";exit 2; }
repo="$(cd "$h/../../.."&&pwd)";case "$out/" in "$repo/"*) echo 'scratch outside source only';exit 2;;esac
sha(){ sha256sum "$1"|cut -d' ' -f1; }
[[ "$(sha "$core/lib/arm64-v8a/libvoxelpreview.so")" == 8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1 ]]
"$RUSTC" -V | grep '^rustc 1\.97\.0 '
grep -q '^Pkg.Revision *= *27\.2\.12479018' "$NDK/source.properties"
llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin";clang="$llvm/aarch64-linux-android29-clang"
for pair in separate common-A common-B;do
 case "$pair" in separate)mode=separate;;*)mode=common;;esac
 python3 -B "$h/prepare.py" "$core/source" "$out/$pair-source" "$mode"
 cmp "$out/$pair-source/source-closure.sha256" "$h/results/$mode-source-331.sha256"
 cmp "$out/$pair-source/exports126.txt" "$h/results/exports126.txt"
done
# Actual full separate-control build from closed source. Old100 archives
# must match prior .24 canonical old artifact hashes; no old binary cache.
RUSTC="$RUSTC" NDK="$NDK" bash "$out/separate-source/native-evaluation/voxel-opt/native/build.sh" "$out/separate"
for f in libvoxelpreview.a libstreaming_preview.a libeditable_streaming.a libscene3_preview.a libeditable_scene3d.a;do
 hash=$(awk -v n="arm/$f" '$2==n{print $1}' "$h/results/old-stage-artifacts.sha256")
 [[ -n "$hash" && "$(sha "$out/separate/$f")" == "$hash" ]]
done
echo 'PASS restored old five canonical ARM archives exactly match pre-reset .24 pins'
# Re-link old100 with those archives and frozen old wrappers. Actual
# byte equality proves old .24 restored, not just matching symbols.
src="$out/separate-source";native="$src/native-evaluation/voxel-opt/native";streaming="$native/../../streaming-android-preview/native";edit="$native/../../streaming-editable-android/native";scene="$native/../../original-scene-present-jni-3d";edit3="$native/../../multi-y-editable-jni"
mkdir "$out/old-relink"
tmp="$(mktemp -d "$out/old-relink/scene3.XXXXXXXX")";ro="$tmp/generated"
python3 -B "$scene/prepare.py" "$ro"
"$clang" -Wall -Wextra -Werror -fPIC -O2 -shared "-ffile-prefix-map=$src=/OpenCore" "-ffile-prefix-map=$out/old-relink=/OpenCoreBuild" "$native/jni.c" "$streaming/jni.c" "$edit/jni.c" "-ffile-prefix-map=$ro=/OpenCoreScene3" "$ro/jni.c" "$edit3/native/jni.c" "$out/separate/libvoxelpreview.a" "$out/separate/libstreaming_preview.a" "$out/separate/libeditable_streaming.a" "$out/separate/libscene3_preview.a" "$out/separate/libeditable_scene3d.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$core/source/native-evaluation/voxel-opt/native/exports.map" -o "$out/old-relink/libvoxelpreview.so"
"$llvm/llvm-strip" --strip-unneeded "$out/old-relink/libvoxelpreview.so"
cmp "$out/old-relink/libvoxelpreview.so" "$core/lib/arm64-v8a/libvoxelpreview.so"
echo 'PASS exact shipped .24 old100 DSO restored byte-for-byte'
rm -rf "$tmp" # only this generated scratch
# Common A uses the same proven old four archive bytes, same canonical
# lexical input paths/optimization/remap as the generated Common builder.
src="$out/common-A-source";native="$src/native-evaluation/voxel-opt/native";streaming="$native/../../streaming-android-preview/native";edit="$native/../../streaming-editable-android/native";scene="$native/../../original-scene-present-jni-3d";edit3="$native/../../multi-y-editable-jni";finite="$native/../../multi-y-finite-jni"
dest="$out/common-A";mkdir "$dest";tmp="$(mktemp -d "$dest/scene3.XXXXXXXX")"
ro="$tmp/generated";python3 -B "$scene/prepare.py" "$ro"
generated="$tmp/finite-common";python3 -B "$finite/prepare-shared.py" "$generated"
common_gen="$generated/shared";finite_gen="$generated/finite"
"$RUSTC" "--remap-path-prefix=$src=/OpenCore" "--remap-path-prefix=$dest=/OpenCoreBuild" "--remap-path-prefix=$common_gen=/OpenCoreFiniteShared" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-name editable_finite_scene3d --crate-type staticlib "$common_gen/lib.rs" -o "$dest/libeditable_finite_scene3d.a"
"$clang" -Wall -Wextra -Werror -fPIC -O2 -shared "-ffile-prefix-map=$src=/OpenCore" "-ffile-prefix-map=$dest=/OpenCoreBuild" "$native/jni.c" "$streaming/jni.c" "$edit/jni.c" "-ffile-prefix-map=$ro=/OpenCoreScene3" "$ro/jni.c" "$edit3/native/jni.c" "-ffile-prefix-map=$finite_gen=/OpenCoreFinite3" "$finite_gen/jni.c" "$out/separate/libvoxelpreview.a" "$out/separate/libstreaming_preview.a" "$out/separate/libeditable_streaming.a" "$out/separate/libscene3_preview.a" "$dest/libeditable_finite_scene3d.a" -lGLESv3 -lEGL -llog -ldl -lm -Wl,--no-undefined,--gc-sections,-z,max-page-size=16384,-z,common-page-size=16384,"--version-script=$native/exports.map" -o "$dest/libvoxelpreview.so"
"$llvm/llvm-strip" --strip-unneeded "$dest/libvoxelpreview.so"
# Verify actual generated finite C wrapper defines exact new26 declared
# names (no other new scoped JNI, test helpers compiled out).
python3 - "$finite_gen/jni.c" "$h/results/exports126.txt" <<'PY'
import re,sys
from pathlib import Path
actual={"Java_io_opencore_voxelpreview_FiniteScene3DPreview_"+n for n in re.findall(r'\bJ\((nativeFinite3D\w+)\)',Path(sys.argv[1]).read_text())}
expected={n for n in Path(sys.argv[2]).read_text().splitlines() if '_FiniteScene3DPreview_' in n}
assert actual==expected and len(actual)==26
print("PASS actual generated F256 C wrapper exact26")
PY
rm -rf "$tmp"
# Common B actual full patched builder from independent closed331 source.
RUSTC="$RUSTC" NDK="$NDK" bash "$out/common-B-source/native-evaluation/voxel-opt/native/build.sh" "$out/common-B"
for f in libvoxelpreview.a libstreaming_preview.a libeditable_streaming.a libscene3_preview.a;do cmp "$out/separate/$f" "$out/common-B/$f";done
cmp "$out/common-A/libeditable_finite_scene3d.a" "$out/common-B/libeditable_finite_scene3d.a"
cmp "$out/common-A/libvoxelpreview.so" "$out/common-B/libvoxelpreview.so"
echo 'PASS common A/B native bytes exact; all four old archives unchanged'
for mode in old-relink separate common-A common-B;do
 d="$out/$mode"
 "$llvm/llvm-readelf" -h -l -d --dyn-syms "$d/libvoxelpreview.so" > "$d/elf.txt"
 "$llvm/llvm-nm" --dynamic --defined-only "$d/libvoxelpreview.so" > "$d/exports.txt"
done
python3 - "$out" "$h/results/exports126.txt" <<'PY'
import hashlib,re,sys
from pathlib import Path
p=Path(sys.argv[1]);new=set(Path(sys.argv[2]).read_text().splitlines());old={n for n in new if "_FiniteScene3DPreview_" not in n};sizes={}
deps={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'}
assert len(new)==126 and len(old)==100
for mode in ('old-relink','separate','common-A','common-B'):
 d=p/mode;txt=(d/'elf.txt').read_text();symbols={l.split()[-1] for l in (d/'exports.txt').read_text().splitlines() if l.strip()}
 assert symbols==(old if mode=='old-relink' else new)
 loads=re.findall(r'^\s+LOAD\s+.*',txt,re.M)
 assert 'AArch64'in txt and len(loads)==4 and all(l.endswith('0x4000') for l in loads)
 assert 'TEXTREL' not in txt and re.search(r'GNU_STACK.*\bRW\b',txt)
 assert set(re.findall(r'Shared library: \[([^]]+)\]',txt))==deps
 b=(d/'libvoxelpreview.so').read_bytes();sizes[mode]=len(b)
 print(mode,len(b),"B",hashlib.sha256(b).hexdigest(),len(symbols),"exact JNI,4x16KiB,nonexec stack,six exact dependencies")
assert sizes["common-A"]==sizes["common-B"]
print("PASS actual ARM code footprint separate−old",sizes["separate"]-sizes["old-relink"],"B; common−separate",sizes["common-A"]-sizes["separate"],"B; not physical RAM or phone performance")
PY
# Exact staged closure after actual build (generated SWD1 files should be
# byte-identical to the source bundle).
for mode in separate common-A common-B;do
 (cd "$out/$mode-source" && sha256sum -c source-closure.sha256 >/dev/null)
done
echo 'PASS exact closed source331 preserved by builds'
