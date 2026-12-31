"""Pure adversarial tests plus exact SDK invocation against an existing build."""
import pathlib
import subprocess
import tempfile
import unittest
import xml.etree.ElementTree as ET
import zipfile
from audit import (ANDROID, ENTRIES, NATIVE, elf_contract, manifest_contract,
                   zip_contract)

SOURCE=ET.fromstring('''<manifest xmlns:android="http://schemas.android.com/apk/res/android"
package="io.opencore.voxelpreview" android:versionCode="11" android:versionName="0.11.0">
<application><activity android:name=".LauncherActivity" android:exported="true"/>
<activity android:name=".MainActivity" android:exported="false"/></application></manifest>''')
TREE='''N: android=http://schemas.android.com/apk/res/android (line=2)
  E: manifest (line=2)
    A: a:versionCode=11
    A: a:versionName="0.11.0" (Raw: "0.11.0")
    A: package="io.opencore.voxelpreview" (Raw: "io.opencore.voxelpreview")
      E: uses-sdk (line=3)
        A: a:minSdkVersion=29
        A: a:targetSdkVersion=35
      E: uses-feature (line=4)
        A: a:glEsVersion=0x00030000
        A: a:required=true
      E: application (line=5)
        A: a:name=".VoxelApplication"
        A: a:allowBackup=false
        A: a:usesCleartextTraffic=false
          E: activity (line=6)
            A: a:name=".LauncherActivity"
            A: a:exported=true
              E: intent-filter (line=7)
                  E: action (line=8)
                    A: a:name="android.intent.action.MAIN"
                  E: category (line=9)
                    A: a:name="android.intent.category.LAUNCHER"
          E: activity (line=10)
            A: a:name=".MainActivity"
            A: a:exported=false
'''.replace("a:","http://schemas.android.com/apk/res/android:")
ELF='''Class: ELF64
Type: DYN (Shared object file)
Machine: AArch64
 LOAD 0x000000 0x000000 0x000000 0x0100 0x0100 R E 0x4000
 LOAD 0x004100 0x008100 0x008100 0x0100 0x0200 RW 0x4000
 GNU_STACK 0x0 0x0 0x0 0x0 0x0 RW 0x0
 Shared library: [libGLESv3.so]
 Shared library: [libEGL.so]
 Shared library: [liblog.so]
 Shared library: [libdl.so]
 Shared library: [libm.so]
 Shared library: [libc.so]
  1: 0 0 FUNC GLOBAL DEFAULT UND external
  2: 0 8 FUNC GLOBAL DEFAULT 13 Java_example
'''

class Audit(unittest.TestCase):
    def test_manifest_accepts_and_rejects(self):
        self.assertEqual(manifest_contract(TREE,SOURCE),
                         {".LauncherActivity":"true",".MainActivity":"false"})
        edits=[("versionCode=11","versionCode=12"),
               ("allowBackup=false","allowBackup=true"),
               ("usesCleartextTraffic=false","usesCleartextTraffic=true"),
               ("exported=false","exported=true"),
               ("exported=false","exported=maybe"),
               ("targetSdkVersion=35","targetSdkVersion=34"),
               ("glEsVersion=0x00030000","glEsVersion=0x00020000"),
               ("android.intent.action.MAIN","evil.action"),
               ("E: activity (line=10)","E: service (line=10)"),
               ("E: uses-feature","E: uses-permission"),
               ('A: package=','A: http://schemas.android.com/apk/res/android:sharedUserId="other"\n    A: package='),
               ("A: http://schemas.android.com/apk/res/android:allowBackup=false",
                "A: http://schemas.android.com/apk/res/android:testOnly=true\n        A: http://schemas.android.com/apk/res/android:allowBackup=false")]
        for a,b in edits:
            with self.subTest(edit=a), self.assertRaises(ValueError):
                manifest_contract(TREE.replace(a,b),SOURCE)

    def test_elf_accepts_and_rejects(self):
        self.assertEqual(elf_contract(ELF,{"Java_example"}),(2,["Java_example"]))
        edits=[("AArch64","x86-64"),("0x4000","0x1000"),("0x008100","0x008200"),
               ("R E 0x4000","RW E 0x4000"),("RW 0x0","RW E 0x0"),
               ("libGLESv3.so","libunexpected.so"),("Java_example","Java_other"),
               ("FUNC GLOBAL DEFAULT 13","OBJECT GLOBAL DEFAULT 13"),
               ("FUNC GLOBAL DEFAULT 13","FUNC WEAK DEFAULT 13")]
        for a,b in edits:
            with self.subTest(edit=a),self.assertRaises(ValueError):
                elf_contract(ELF.replace(a,b),{"Java_example"})
        for tail in ["\nTEXTREL","\n(RPATH)","\n(RUNPATH)",
                     "\n3: 0 0 FUNC WEAK DEFAULT ABS extra"]:
            with self.subTest(tail=tail),self.assertRaises(ValueError):
                elf_contract(ELF+tail,{"Java_example"})

    def test_zip_rejects_extra_and_unaligned_and_wrong_so(self):
        with tempfile.TemporaryDirectory() as td:
            p=pathlib.Path(td)/"bad.apk"
            for extra in [True,False]:
                with zipfile.ZipFile(p,"w") as z:
                    for n in sorted(ENTRIES): z.writestr(n,b"test")
                    if extra: z.writestr("assets/secret",b"not allowed")
                with self.assertRaises(ValueError): zip_contract(p,b"test")
                with self.assertRaises(ValueError): zip_contract(p,b"wrong")

if __name__=="__main__": unittest.main()
