# Independently derived 0.23 DEX class addition allowlist

This source-only proof was derived from the exact reviewed **pre-signing**
Android source assembly, not from an eventual APK. No DEX or APK is stored
here, no physical installation or Android runtime test is implied.

The source assembly contains 73 regular Java source files: the prior signed
0.22 source has 61 Java paths; all are retained. Exactly 12 reviewed editable
3D class-family files are added. Exactly five existing files differ:
`EglOwnerLoop.java`, `StreamingEntryGate.java`, `LauncherActivity.java`,
and the local version-only `ManualFeedback.java` / `FeedbackPanel.java`.
All other Java files are byte-identical to signed 0.22 source commit
`17a198b04473656755be107c873d1ba0a3d351ab`.
The complete independently checked source file hashes relative to
`voxel-opt/android/src` are in `reviewed-sources.sha256`.

The exact assembly was compiled independently using the existing SDK35
`android.jar`, Java 8 target and the same official D8 options as
`voxel-opt/package.sh`: `--release --min-api 29 --lib android.jar`.
The resulting scratch DEX had 670,952 bytes and SHA256
`804febbdeab7a1c101c6f8a27c2ab2e73e5347ab63d225e8babe4901ec0c8e5b`.
All previous signed 0.22 DEX 535 class descriptors were retained.
The independently parsed exact new 82 descriptors, 617 total, are in
`approved-added-dex-classes.txt` (sorted ASCII one descriptor per line).
Its SHA256 is
`706b1c8da1cb2b98ce0d7a6f8bd42ba3548d1a0053e7ff49fcbeede07842cab6`.
The old 74 JNI descriptors remain exact; 26 additional declarations exactly
match the explicit reviewed native prototype map in
`../release-023-candidate-gate/gate.py`. Additions are the reviewed 12
editable source class families plus generated nested declarations from
the previously existing modified launcher/entry/owner classes. No
test/fixture/host/observer/third-party helper was included.

The separately compiled manifest-only AAPT2 binary tree matched the prior
signed 0.22 binary tree except versionCode 23, versionName 0.23.0 and exactly
one appended nonexported internal Activity
`.EditableScene3DManualActivity`, `singleTop`,
`configChanges="orientation|screenSize|keyboardHidden"`
(actual typed AXML integer 1184 / 0x4a0), no intent filter. The reviewed
source manifest SHA256 is
`f6ded7e155e8bb25296bf76329a24b0b5c1fd4b09b56fabe6fa9016fe68ecfe2`.

Use this independently approved descriptor list and separately known hash
as explicit inputs to the candidate APK/Core gate. Do not regenerate the
allowlist from an unreviewed APK to make that gate pass. A further source
change requires a new independent source review. This is a source/DEX
composition proof only; actual signed APK and Core verification remain
separate gates.
