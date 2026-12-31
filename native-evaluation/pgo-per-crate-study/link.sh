#!/usr/bin/env bash
# Actual exact selected proof A/S/F combined host JNI. S only F256 archive
# from prior profile-use B; all other archive bytes exactly A. No retraining.
set -euo pipefail
h=$(cd "$(dirname "$0")"&&pwd);repo=$(cd "$h/../.."&&pwd);qa="$repo/native-evaluation";p="$qa/pgo-native-jni-study"
[[ $# == 3 ]]||{ echo 'usage: link.sh EXACT_PRIOR_PGO_PREP EXACT_025_HOST_PROOF OUT' >&2;exit 2;}
root=$(realpath "$1");host=$(realpath "$2");out=$(realpath -m "$3");[[ ! -e "$out" && "$out" != "$repo/"* ]];mkdir -m700 "$out"
(cd "$p";sha256sum -c SHA256SUMS >/dev/null)
[[ "$(sha256sum "$h/results/inputs.sha256"|cut -d' ' -f1)" == cf4456ec1f03b2e82a577dee10c77cbc105bce97f1454ffde5d17c28ed9305a2 ]]
(cd "$root";sha256sum -c "$h/results/inputs.sha256" >/dev/null;sha256sum -c generated.sha256 >/dev/null)
(cd "$host";sha256sum -c "$qa/scene3-transient-upload-study/results/host-inputs.sha256" >/dev/null)
(cd "$repo";sha256sum -c "$qa/voxel-opt/release-025-native-preparation/results/host-test-source.sha256" >/dev/null)
ne="$root/source/native-evaluation";n="$ne/voxel-opt/native";stream="$ne/streaming-android-preview";edit="$ne/streaming-editable-android";ro="$root/generated/readonly/generated";f="$root/generated/f256/generated"
for arm in A S F;do
 mkdir -m700 "$out/$arm"
 case "$arm" in A) base=A;fin=A;;S) base=A;fin=B;;F) base=B;fin=B;;esac
 # Exact same host cc flags/source/ordered archives as prior A/B link;
 # no profiler runtime, no product wrapper changes.
 cc -Wall -Wextra -Werror -O2 -fPIC -shared -DSCENE_HOST_TEST -DEDIT3_HOST_TEST -I "$host/old100/include" \
 "$n/jni.c" "$stream/native/jni.c" "$edit/native/jni.c" "$ro/jni.c" "$qa/original-scene-jni-3d/tests/host-egl.c" "$qa/original-scene-present-jni-3d/tests/present-egl.c" "$ne/multi-y-editable-jni/native/jni.c" "$ne/multi-y-editable-jni/tests/egl.c" "$f/jni.c" "$f/tests/egl.c" \
 "$root/$base/libvoxelpreview.a" "$root/$base/libstreaming_preview.a" "$root/$base/libeditable_streaming.a" "$root/$base/libscene3_preview.a" "$root/$base/libeditable_scene3d.a" "$root/$fin/libfinite_scene3d.a" \
 -l:libGLESv2.so.2 -l:libEGL.so.1 -ldl -lm -lpthread "-Wl,--no-undefined,--gc-sections,--version-script=$host/full-host.map" -o "$out/$arm/libvoxelpreview.so"
done
cmp "$out/A/libvoxelpreview.so" "$root/A/libvoxelpreview.so";cmp "$out/F/libvoxelpreview.so" "$root/B/libvoxelpreview.so"
python3 - "$out" "$host/full-host.map" <<'PY'
from pathlib import Path
import hashlib,sys,re,subprocess,json
out=Path(sys.argv[1]);expected=set(re.findall(r'\b(Java_\w+);',Path(sys.argv[2]).read_text()));assert len(expected)==153
proof={}
for a in ('A','S','F'):
 p=out/a/'libvoxelpreview.so';n=subprocess.check_output(['nm','-D','--defined-only',str(p)],text=True);actual={x.split()[-1]for x in n.splitlines()};assert actual==expected
 assert '__llvm_profile_instrument_target'not in subprocess.check_output(['nm',str(p)],text=True)
 sec={}
 for l in subprocess.check_output(['size','-A',str(p)],text=True).splitlines():
  q=l.split()
  if len(q)==3 and q[0]in ('.text','.rodata','.data.rel.ro','.data','.bss'):sec[q[0]]=int(q[1])
 proof[a]={'file_bytes':p.stat().st_size,'sha256':hashlib.sha256(p.read_bytes()).hexdigest(),'selected_sections':sec,'jni_exports':len(actual),'profile_runtime':False}
(out/'link-proof.json').write_text(json.dumps(proof,indent=2,sort_keys=True)+'\n');print('PASS A/F exact prior DSO byte CMP; S only profile-use F256 archive, all153 scoped exports/no profile runtime',proof['S'])
PY
(cd "$root";sha256sum -c "$h/results/inputs.sha256" >/dev/null;sha256sum -c generated.sha256 >/dev/null)
