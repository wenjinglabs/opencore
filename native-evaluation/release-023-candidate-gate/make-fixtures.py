#!/usr/bin/env python3
"""Authored synthetic contract binaries, never a release APK or app."""
import sys,zipfile
from pathlib import Path
import gate
r=Path(sys.argv[1]);oldapk=Path(sys.argv[2]);oldmanifest=Path(sys.argv[3]);r.mkdir(parents=True,exist_ok=True)
# The source manifest pair is the real 0.22 baseline plus only the planned
# new Activity. No production change. AAPT compiles these isolated fixtures.
a=oldmanifest.read_bytes();req=gate.req
req(a.count(b'android:versionCode="22"')==a.count(b'android:versionName="0.22.0"')==1,'exact old')
b=a.replace(b'android:versionCode="22"',b'android:versionCode="23"').replace(b'android:versionName="0.22.0"',b'android:versionName="0.23.0"')
b=b.replace(b'    </application>',b'        <activity android:name=".EditableScene3DManualActivity" android:exported="false" android:launchMode="singleTop" android:configChanges="orientation|screenSize|keyboardHidden"/>\n    </application>')
gate.source_manifest_pair(a,b)
for name,c in [('valid',b),('exported',b.replace(b'.EditableScene3DManualActivity" android:exported="false"',b'.EditableScene3DManualActivity" android:exported="true"')),('permission',b.replace(b'    <application',b'    <uses-permission android:name="android.permission.INTERNET"/>\n    <application'))]:
 d=r/name;d.mkdir();(d/'AndroidManifest.xml').write_bytes(c)
for name,b in [('binder-good',gate.expected_binder()),('binder-bad-proto',gate.expected_binder().replace(b'static native long[] nativeEditable3DInfo(long s);',b'static native int[] nativeEditable3DInfo(long s);')),('binder-bad-loader',gate.BINDER.read_bytes())]:
 d=r/name;d.mkdir();(d/'EditableScene3DPreview.java').write_bytes(b)
# Extra host/test helper in a *synthetic* DEX only.
(r/'binder-good'/'EditableScene3DPreviewHostTest.java').write_text('package io.opencore.voxelpreview; final class EditableScene3DPreviewHostTest {}\n')
with zipfile.ZipFile(oldapk) as z:(r/'old.dex').write_bytes(z.read('classes.dex'))
