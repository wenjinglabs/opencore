#!/usr/bin/env python3
"""Create isolated exact four-file production candidate patch, never apply."""
from pathlib import Path
import difflib,re,sys
h=Path(__file__).resolve().parent;repo=h.parent.parent;rel=Path('native-evaluation/voxel-opt')
scene='original-scene-present-jni-3d';prefix='Java_io_opencore_voxelpreview_OriginalScene3DPreview_'
names=[]
for p in (h.parent/'original-scene-jni-3d/native/jni.c',h/'native/default_jni.c'):
 names.extend(re.findall(r'\bJ\((nativeScene\w+)\)',p.read_text()))
assert len(names)==22 and len(set(names))==22
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit('exact release context mismatch '+a)
 return s.replace(a,b)
def diff(p,s,new):
 return ''.join(difflib.unified_diff(s.splitlines(True),new.splitlines(True),fromfile=f'a/{p}',tofile=f'b/{p}'))
patch=''
p=rel/'native/build.sh';s=(repo/p).read_text()
new=once(s,'llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"','''# Reviewed original 3D CPU scene + explicit EGL default-surface extension.
scene="$root/../../original-scene-present-jni-3d"
scene_tmp="$(mktemp -d "$out/scene3.XXXXXXXX")"
trap 'rm -rf "$scene_tmp"' EXIT
scene_gen="$scene_tmp/generated"
python3 "$scene/prepare.py" "$scene_gen"
"$RUSTC" "__DOLLAR__{remap[@]}" "--remap-path-prefix=$scene_gen=/OpenCoreScene3" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-name scene3_preview --crate-type staticlib "$scene_gen/lib.rs" -o "$out/libscene3_preview.a"
llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"'''.replace('__DOLLAR__','$'))
new=once(new,'"$editable/jni.c" "$out/libvoxelpreview.a"','"$editable/jni.c" "-ffile-prefix-map=$scene_gen=/OpenCoreScene3" "$scene_gen/jni.c" "$out/libvoxelpreview.a"')
new=once(new,'"$out/libeditable_streaming.a" -lGLESv3','"$out/libeditable_streaming.a" "$out/libscene3_preview.a" -lGLESv3')
patch+=diff(p,s,new)
p=rel/'native/exports.map';s=(repo/p).read_text()
assert len(re.findall(r'^\s*Java_\w+;',s,re.M))==52
new=once(s,' local: *;',''.join('  '+prefix+n+';\n'for n in names)+' local: *;');patch+=diff(p,s,new)
p=rel/'typed-inspector-qa/run-host.sh';s=(repo/p).read_text()
new=once(s,'"$CC" -Wall -Wextra -Werror -O2 -fPIC -shared -I "$out/include" "$native/jni.c"','''# Host-only exact reviewed 3D bridge, linked into the same production-shaped DSO.
scene="$root/../original-scene-present-jni-3d"; scene_base="$root/../original-scene-jni-3d"
scene_tmp="$(mktemp -d "$out/scene3-source.XXXXXXXX")"; scene_gen="$scene_tmp/generated"
python3 "$scene/prepare.py" "$scene_gen"
"$RUSTC" "__DOLLAR__{flags[@]}" -Coverflow-checks=yes -Awarnings --cfg service_fault --crate-name scene3_preview --crate-type staticlib "$scene_gen/lib.rs" -o "$out/libscene3_preview.a"
# Host-only test helpers exposed only by the expanded host map; Android map stays exact74.
python3 "$scene/tests/host-map.py" "$native/exports.map" "$out/scene3-host.map"
"$CC" -Wall -Wextra -Werror -O2 -fPIC -shared -DSCENE_HOST_TEST -I "$out/include" "$native/jni.c"'''.replace('__DOLLAR__','$'))
new=once(new,'"$editable/native/jni.c" "$out/libvoxelpreview.a"','"$editable/native/jni.c" "$scene_gen/jni.c" "$scene_base/tests/host-egl.c" "$scene/tests/present-egl.c" "$out/libvoxelpreview.a"')
new=once(new,'"$out/libeditable_streaming.a" \\','"$out/libeditable_streaming.a" "$out/libscene3_preview.a" \\')
new=once(new,'--version-script=$native/exports.map','--version-script=$out/scene3-host.map')
new+='''
# Exact original offscreen and default-pbuffer scene tests against combined DSO.
python3 "$scene/tests/extend-tests.py" "$out/scene3-java" voxelpreview
"$JAVAC" -encoding UTF-8 -cp "$out/classes" -d "$out/classes" "$out/scene3-java/"*.java
for name in Scene3DHostTest Scene3DIndependent Scene3DPresentHostTest; do
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$JAVA" -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" "io.opencore.voxelpreview.$name"
done
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$JAVA" -Xcheck:jni -ea -Djava.library.path="$out" -cp "$out/classes" io.opencore.voxelpreview.CombinedSceneIsolationTest "$(mktemp -d "$out/scene3-isolation.XXXXXXXX")"
'''
patch+=diff(p,s,new)
p=rel/'release-audit/bundle.py';s=(repo/p).read_text();cl=(h/'release-closure-extra.txt').read_text().splitlines()
assert len(set(cl))==len(cl) and all((repo/f).is_file() for f in cl)
new=once(s,'"streaming-world-delta-filesdir/src/lib.rs"}','"streaming-world-delta-filesdir/src/lib.rs",\n       # Exact original 3D generation + explicit default-surface JNI closure only.\n'+''.join('       "'+f.removeprefix("native-evaluation/")+'",\n' for f in cl[:-1])+'       "'+cl[-1].removeprefix("native-evaluation/")+'"}')
patch+=diff(p,s,new)
Path(sys.argv[1]).write_text(patch)
