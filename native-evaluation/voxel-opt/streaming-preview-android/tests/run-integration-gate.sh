#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
android="${1:?pass staging or integrated Android tree}"
source="$android/src/io/opencore/voxelpreview"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -d "$out" "$source/WorldSlotGate.java" "$here/StreamingLauncherGateTest.java"
java -cp "$out" io.opencore.voxelpreview.StreamingLauncherGateTest
python3 - "$android" <<'PYTEST'
import sys,pathlib,xml.etree.ElementTree as ET
a=pathlib.Path(sys.argv[1]);m=ET.parse(a/'AndroidManifest.xml').getroot()
android='{http://schemas.android.com/apk/res/android}'
assert not m.findall('uses-permission')
activities=[x for x in m.findall('application/activity') if x.get(android+'name')=='.StreamingPreviewActivity']
assert len(activities)==1 and activities[0].get(android+'exported')=='false' and not activities[0].findall('intent-filter')
manifest_src=(a/'AndroidManifest.xml').read_text()
assert '.MainActivity' in manifest_src and '.TypedSectionViewerActivity' in manifest_src
s=(a/'src/io/opencore/voxelpreview/LauncherActivity.java').read_text()
m=s[s.index('private void openStreamingPreview()'):s.index('private void openSlot(int slot)')]
assert m.index('slotGate.authorizeOpen(token)')<m.index('StreamingPreviewLaunch.open(this)')<m.index('slotGate.launchFailed(token)')
assert 'streamingPreview.setEnabled(slotGate.canOpenPreview())' in s
assert 'StreamingPreviewLaunch.cancelUnclaimed()' in s
assert 'streamingPreview.setOnClickListener(v->openStreamingPreview())' in s
print('PASS exact nonexported/permission-free manifest and explicit launcher entry source gates')
PYTEST
