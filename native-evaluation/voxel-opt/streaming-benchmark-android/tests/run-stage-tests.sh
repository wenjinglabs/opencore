#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
android="${1:?explicit staged Android tree}"
src="$android/src/io/opencore/voxelpreview"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
common="$src/BenchmarkPlan.java $src/BenchmarkRunner.java $src/BenchmarkReport.java $src/BenchmarkSession.java $src/StreamingNativeContract.java"
$compiler -encoding UTF-8 -d "$out" $common "$src/BenchmarkImportGate.java" "$src/BenchmarkPlanBytes.java" "$src/StreamingEntryGate.java" "$here/BenchmarkAndroidContractTest.java"
java -cp "$out" io.opencore.voxelpreview.BenchmarkAndroidContractTest
if [ -n "${HOST_JNI_DIR:-}" ]; then
  $compiler -encoding UTF-8 -cp "$HOST_JNI_DIR/classes" -d "$out" $common "$here/BenchmarkAndroidActualHostTest.java"
  EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -Djava.library.path="$HOST_JNI_DIR" -cp "$out:$HOST_JNI_DIR/classes" io.opencore.voxelpreview.BenchmarkAndroidActualHostTest
fi
python3 - "$android" <<'PYTEST'
import pathlib,sys,re,xml.etree.ElementTree as E
p=pathlib.Path(sys.argv[1]);m=E.parse(p/'AndroidManifest.xml').getroot();a='{http://schemas.android.com/apk/res/android}'
version=(m.get(a+'versionCode'),m.get(a+'versionName'))
assert version in (('17','0.17.0'),('18','0.18.0'),('19','0.19.0'),('20','0.20.0'),('21','0.21.0'),('22','0.22.0'),('23','0.23.0'),('24','0.24.0')) and not m.findall('uses-permission')
items=m.findall('application/activity');names={x.get(a+'name') for x in items}
expected={'.LauncherActivity','.MainActivity','.TypedSectionViewerActivity','.StreamingPreviewActivity','.StreamingBenchmarkActivity'}
if '.EditableStreamingActivity' in names:
    assert version in (('18','0.18.0'),('19','0.19.0'),('20','0.20.0'),('21','0.21.0'),('22','0.22.0'),('23','0.23.0'),('24','0.24.0'))
    expected.add('.EditableStreamingActivity')
    e=[x for x in items if x.get(a+'name')=='.EditableStreamingActivity'][0]
    assert e.get(a+'exported')=='false' and not e.findall('intent-filter')
else:assert version not in (('19','0.19.0'),('20','0.20.0'),('21','0.21.0'),('22','0.22.0'),('23','0.23.0'),('24','0.24.0'))
if version in (('21','0.21.0'),('22','0.22.0'),('23','0.23.0'),('24','0.24.0')):expected.add('.OriginalScene3DManualActivity')
if version in (('23','0.23.0'),('24','0.24.0')):expected.add('.EditableScene3DManualActivity')
assert len(items)==len(expected) and names==expected and [x.get(a+'name') for x in items if x.get(a+'exported')=='true']==['.LauncherActivity']
b=[x for x in items if x.get(a+'name')=='.StreamingBenchmarkActivity'][0];assert b.get(a+'exported')=='false' and not b.findall('intent-filter')
assert all(x.get(a+'exported')=='false' and not x.findall('intent-filter') for x in items if x.get(a+'name')!='.LauncherActivity')
s=p/'src/io/opencore/voxelpreview';l=(s/'LauncherActivity.java').read_text();d=(s/'BenchmarkPlanDocuments.java').read_text();x=(s/'StreamingBenchmarkActivity.java').read_text();r=(s/'StreamingPreviewActivity.java').read_text()
assert 'Intent.ACTION_OPEN_DOCUMENT' in l and 'IMPORT_BENCHMARK=194' in l and 'benchmarkGate.beginRead(t)' in l and 'benchmarkGate.finishRead(t,plan)' in l
assert l.index('slotGate.authorizeOpen(token)',l.index('private void startBenchmarkPlan()'))<l.index('BenchmarkLaunch.open(this,plan)')
assert 'takePersistableUriPermission' not in d+l and 'getPath()' not in d and '"content".equals(uri.getScheme())' in d
assert 'StreamingPreviewActivity.benchmarkApi()' in x and not re.search(r'\bnative\s+[\w\[\]]+\s+\w+\s*\(',x)
assert r.count('private static native ')==8 and 'static StreamingNativeContract.Api benchmarkApi(){return NATIVE;}' in r
assert 'setPreserveEGLContextOnPause(false)' in x and 'session.knownStopped()' in x and 'view.onPause()' in x
assert 'ClipboardManager' in x and 'System.loadLibrary("voxelpreview")' in x
print('PASS staged exact manifest/SAF/launch/JNI/no persistence/network source gates')
PYTEST
