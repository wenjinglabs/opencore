#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
android="${1:?explicit staged Android tree}"
src="$android/src/io/opencore/voxelpreview"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -d "$out" "$src/StreamingEntryGate.java" "$here/EditableEntryGateTest.java"
java -cp "$out" io.opencore.voxelpreview.EditableEntryGateTest
if [ -n "${HOST_JNI_DIR:-}" ]; then
 $compiler -encoding UTF-8 -cp "$HOST_JNI_DIR/classes" -d "$out" "$src/EditableNativeContract.java" "$src/EditableRoute.java" "$here/EditableRouteHostTest.java"
 mkdir "$out/world"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$HOST_JNI_DIR" -cp "$out:$HOST_JNI_DIR/classes" io.opencore.voxelpreview.EditableRouteHostTest "$out/world"
fi
python3 - "$android" "$here/../../../streaming-editable-android/tests/io/opencore/voxelpreview/EditableStreamingActivity.java" <<'PYTEST'
import pathlib,sys,re,xml.etree.ElementTree as E
p=pathlib.Path(sys.argv[1]);a='{http://schemas.android.com/apk/res/android}';m=E.parse(p/'AndroidManifest.xml').getroot()
version=(m.get(a+'versionCode'),m.get(a+'versionName'))
assert version in (('18','0.18.0'),('19','0.19.0'),('20','0.20.0'),('21','0.21.0'),('22','0.22.0'),('23','0.23.0'),('24','0.24.0')) and not m.findall('uses-permission')
activities=m.findall('application/activity');expected={'.LauncherActivity','.MainActivity','.TypedSectionViewerActivity','.StreamingPreviewActivity','.StreamingBenchmarkActivity','.EditableStreamingActivity'}
if version in (('21','0.21.0'),('22','0.22.0'),('23','0.23.0'),('24','0.24.0')):expected.add('.OriginalScene3DManualActivity')
if version in (('23','0.23.0'),('24','0.24.0')):expected.add('.EditableScene3DManualActivity')
assert len(activities)==len(expected) and {x.get(a+'name') for x in activities}==expected
assert [x.get(a+'name') for x in activities if x.get(a+'exported')=='true']==['.LauncherActivity']
assert all(x.get(a+'exported')=='false' and not x.findall('intent-filter') for x in activities if x.get(a+'name')!='.LauncherActivity')
editable=[x for x in activities if x.get(a+'name')=='.EditableStreamingActivity'][0];assert editable.get(a+'exported')=='false' and not editable.findall('intent-filter')
s=p/'src/io/opencore/voxelpreview';x=(s/'EditableStreamingActivity.java').read_text();l=(s/'LauncherActivity.java').read_text()
pat=r'\bstatic native\s+([\w\[\]]+)\s+(nativeEditable\w+)\(([^)]*)\);'
def sig(text):return [(a,b,[c.strip().split()[0] for c in d.split(',')] if d.strip() else []) for a,b,d in re.findall(pat,text)]
ref=pathlib.Path(sys.argv[2]).read_text();assert len(sig(x))==15 and sig(x)==sig(ref)
assert 'Context app' in x and 'nativeEditableOpen(app,c,x,z)' in x and 'System.loadLibrary("voxelpreview")' in x
assert 'setPreserveEGLContextOnPause(false)' in x and 'view.onPause()' in x and 'EditableRoute.Context stopped=route.pause();route.knownStopped(stopped)' in x
assert 'nativeEditableDiscardReopen(s,g,r,o,c,x,z)' in x and 'route.confirmAbandon(t,stamp)' in x
assert 'route.refreshOpen()' in x and 'route.allowAttach()' in x
assert l.index('slotGate.authorizeOpen(token)',l.index('private void launchEditable'))<l.index('EditableLaunch.open(this',l.index('private void launchEditable'))
assert 'EditableLaunch.resume(this)' in l and 'EditableLaunch.cancelUnclaimed()' in l
assert 'nativeEditable' not in l and 'takePersistableUriPermission' not in x and 'getFile' not in x and 'getPath()' not in x
print('PASS exact frozen 15 JNI signatures, nonexported manifest, explicit shared lease/Context/no import/network source gates')
PYTEST
