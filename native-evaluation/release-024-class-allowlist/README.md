# Independently derived 0.24 DEX class allowlist

Source-only pre-signing proof from the exact independently reviewed 0.24
Android source composition. This list was **not derived from an eventual
signed candidate APK**. No DEX or APK is stored here. No physical device,
Android window, installation, presentation or performance claim.

The prior signed 0.23 source was local commit
`6cf9ad3f26fde5bed134ab840fdb143cdd66a192`, tree
`138f92a72fa4a4091a1fd039cd8a8a9d9ec3fe4d`. All 73 exact previously
reviewed Java files were checked against that commit and its source hash
list. The independently approved composition has 74 regular Java files:
one new `EditableScene3DInteractiveTicker.java` (reviewed SHA256
`ea0983b0a64be32701d3d7cd43aeeab721df2a214792ced8e02123289dfa5896`);
exactly four replacements of existing paths:

* `EditableScene3DManualActivity.java`, exact reviewed interactive
  Android candidate SHA256
  `ab00c2542fe0328a692cdb9f7ac159bab0ba15aca2c8d6cbc445a5b15a79f437`.
* `EditableScene3DManualSession.java`, exact reviewed coordinator SHA256
  `04eb005d0a11f7bf29c29da50647e536551dc1036a6cba1ac1cf1a3a0f6a01c6`.
* `ManualFeedback.java` and `FeedbackPanel.java` only change the
  prospective local report version to 0.24.0 and preserve prior 0.23.0
  as independently reviewed released local encoding. These are local
  draft/copy gates, not transport or deployment authority.

The prior 69 other Java paths remain byte-identical. The complete
independently checked source hash list relative to `voxel-opt/android/src`
is `reviewed-sources.sha256` with SHA256
`58aedcd2ff874e17eeb883a766ab1b6d57a6e31dd1bf2249572552625ad73bb7`.

Using exact existing SDK35 `android.jar`, Java 8 target and production
D8 options `--release --min-api 29 --lib android.jar`, the independently
compiled pre-signing scratch DEX is 692,564 bytes, SHA256
`c1c71dc422af6fb27340643749abe42c91f859ba82e3bf020e80318e14e5f638`.
The independent binary DEX parser checked checksums, class/member
descriptors and static native prototypes. All 617 prior class descriptors
remain; exactly 25 new descriptors (642 total) are listed one per sorted
ASCII line in `approved-added-dex-classes.txt`,
SHA256 `83c559cfc8484f71ce836bfa3134dff56d53b1857b5f8d72f10859c126afbf2b`.
No classes are removed; `approved-removed-dex-classes.txt` is intentionally
empty. The complete list SHA256 is
`628bdaa38bfe1b3ad478dc38ccf16c3553e7b53698b4984c11ba7da4ed2c6dc6`.
All additions are in the reviewed ticker or additional nested/synthetic
classes for the two updated editable classes. The exact 100 static
native JNI prototype map is unchanged from the previously verified 0.23
APK (no new JNI). No test/fixture/observer/third-party helper.

The separately compiled manifest-only AAPT2 typed binary tree is exactly
the prior signed 0.23 tree except versionCode=24/versionName=0.24.0.
All eight existing Activity declarations, launch modes, sole exported
Launcher intent, permissions (none), SDK29/35, application policy and
exact prior editable Activity configChanges are unchanged.
Reviewed source manifest is pinned by `reviewed-manifest.sha256`.

Worker local schema remains exact verified released 0.23
`4734a5c30cef987cf57a198cfc25f5b41116ee04f70597cfb9780240e7faf1dd`,
handler and migration unchanged. No prospective 0.24 or new report
kind admitted and no actual network/endpoint/automatic collection allowed
by this composition.

Use these exact independently reviewed pins for candidate source and
binary comparison. Do not regenerate the allowlist from an unreviewed
APK. Changes to the approved Android source/manifest require another
independent review. Signed APK/Core, actual host regression, source
commit/remote and native byte-identity verification remain separate gates.
