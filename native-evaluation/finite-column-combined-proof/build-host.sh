#!/usr/bin/env bash
# Actual host-only combined native126+27 test helpers, same exact owner library.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../.."&&pwd)";qa="$repo/native-evaluation"
: "${RUSTC:?verified Rust1.97}"
[[ $# == 2 ]]||{ echo 'usage: build-host.sh EXACT_SELECTED_HOST_PROOF FRESH_COMPLETED_ARM_PROOF';exit 2;}
prior="$(realpath "$1")";out="$(realpath "$2")";old="$prior/old100";src="$out/source";dest="$out/host";[[ ! -e "$dest" ]]||exit 2;mkdir "$dest"
r="$qa/voxel-opt/release-025-native-preparation/results"
[[ "$(sha256sum "$r/restored-old-host.sha256"|cut -d' ' -f1)" == 3b408c8c2693610ddbc2ca79a9a7e29556d19af116ead1a2a7ec41c4db7ed9fb ]]
[[ "$(sha256sum "$r/host-test-source.sha256"|cut -d' ' -f1)" == 50b86e2b33d7f1aff0b0d308d64a89f29715e559e37583216f0f756f36009885 ]]
[[ "$(sha256sum "$prior/separate/libvoxelpreview.so"|cut -d' ' -f1)" == eb8ec04253988a3bb0ca1e242363aa5b703cf7a6ba5995b8d72d2f5a501bd6dd ]]
[[ "$(sha256sum "$prior/full-host.map"|cut -d' ' -f1)" == 2b10ebde5dda2619416517b5037f7f7ddf2efb343c8461d8545ae33c4ce3dbd8 ]]
(cd "$old";sha256sum -c "$r/restored-old-host.sha256";sha256sum -c "$h/old-host-archives.sha256")
(cd "$repo";sha256sum -c "$r/host-test-source.sha256" >/dev/null)
(cd "$src";sha256sum -c source-closure.sha256 >/dev/null;sha256sum -c aux-proof.sha256 >/dev/null)
f="$(realpath "$(cat "$out/generated-pointer")")";ro="$(realpath "$(cat "$out/readonly-pointer")")"
case "$f/" in "$out/arm/"*) ;;*)exit 2;;esac
case "$ro/" in "$out/arm/"*) ;;*)exit 2;;esac
ne="$src/native-evaluation";native="$ne/voxel-opt/native";stream="$ne/streaming-android-preview";edit="$ne/streaming-editable-android";edit3="$ne/multi-y-editable-jni"
# Use the same prior restored old five static archive bytes exactly in all
# independently generated A/C host comparators. Host-only flags and map.
oldnames=(libvoxelpreview.a libstreaming_preview.a libeditable_streaming.a libscene3_preview.a libeditable_scene3d.a)
for n in "${oldnames[@]}";do cp "$old/$n" "$dest/$n";cmp "$old/$n" "$dest/$n";done
remap=("--remap-path-prefix=$src=/OpenCore" "--remap-path-prefix=$out/arm=/OpenCoreBuild" "--remap-path-prefix=$dest=/OpenCoreHost" "--remap-path-prefix=$f=/OpenCoreFinite3")
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --cfg scene_edit_jni_test --cfg service_fault --crate-type staticlib)
"$RUSTC" "${remap[@]}" "${flags[@]}" --crate-name finite_scene3d "$f/lib.rs" -o "$dest/libfinite_scene3d.a"
ccflags=(-Wall -Wextra -Werror -O2 -fPIC -shared -DSCENE_HOST_TEST -DEDIT3_HOST_TEST -I "$old/include" "-ffile-prefix-map=$src=/OpenCore" "-ffile-prefix-map=$out/arm=/OpenCoreBuild" "-ffile-prefix-map=$ro=/OpenCoreScene3" "-ffile-prefix-map=$f=/OpenCoreFinite3")
base_c=("$native/jni.c" "$stream/native/jni.c" "$edit/native/jni.c" "$ro/jni.c" "$qa/original-scene-jni-3d/tests/host-egl.c" "$qa/original-scene-present-jni-3d/tests/present-egl.c" "$edit3/native/jni.c" "$edit3/tests/egl.c")
base_a=();for n in "${oldnames[@]}";do base_a+=("$dest/$n");done
cc "${ccflags[@]}" "${base_c[@]}" "$f/jni.c" "$f/tests/egl.c" "${base_a[@]}" "$dest/libfinite_scene3d.a" -l:libGLESv2.so.2 -l:libEGL.so.1 -ldl -lm -lpthread "-Wl,--no-undefined,--gc-sections,--version-script=$prior/full-host.map" -o "$dest/libvoxelpreview.so"
python3 - "$dest" "$prior/full-host.map" "$r/exports126.txt" <<'PY'
import re,subprocess,sys
from pathlib import Path
d,e,p=map(Path,sys.argv[1:]);expected=set(re.findall(r'\b(Java_\w+);',e.read_text()));prod=set(p.read_text().splitlines());actual={x.split()[-1]for x in subprocess.check_output(['nm','-D','--defined-only',str(d/'libvoxelpreview.so')],text=True).splitlines()}
assert actual==expected and len(actual)==153 and prod<=actual and len(prod)==126
print('PASS host exactly126 production JNI +27 test-only helpers')
PY
(cd "$dest";sha256sum "${oldnames[@]}" libfinite_scene3d.a libvoxelpreview.so >artifacts.sha256;cat artifacts.sha256)
