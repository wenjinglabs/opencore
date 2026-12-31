# Actual 0.23 signed APK and exact source audit

This extends the earlier isolated candidate gate only after the actual signed
artifact and selected source commit were available. Dot cloud read-only verification;
no release signing, code/source mutation, publication, installation, remote gameplay,
Android hardware, display or performance claim.

## Actual signed APK PASS

`OpenCoreVoxelPreview-0.23.0-arm64.apk`: 1,794,663 bytes, SHA256
`7af1a81561bfb30dfe54951ca1c1cb3e3e2df479a70108a608b78abf0ef61467`.
Same previous signer certificate SHA256
`d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`
and same prior public key. Official apksigner v3 verifies, aapt2 permissions
none, zipalign 16KiB passes; after tools both exact archive hashes rechecked.
Single native ARM64 DSO, uncompressed data offset311296 independently aligned,
1,456,488 bytes SHA
`8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1`.
Four 16KiB PT_LOAD, exact prior dynamic dependencies, no host helper symbols.
Full binary AXML typed tree matches prior except versionCode23/versionName0.23.0
and approved eighth internal `.EditableScene3DManualActivity`, exported false,
singleTop/configChanges1184 (0x4a0), no filter. Sole Launcher exported,
SDK29/35, GLES3, no permissions or other component/security policy changes.

617 DEX classes, all prior535 retained; 82 new class identities exactly equal
independently reviewed class list SHA
`706b1c8da1cb2b98ce0d7a6f8bd42ba3548d1a0053e7ff49fcbeede07842cab6`.
Old74 static native JVM prototypes exactly unchanged and approved new26 exact,
100 DEX and actual ELF JNI symbols match. More strongly, actual signed APK's
`classes.dex` is **byte-identical** to independent reviewer fully composed
source D8 compilation: 670,952B SHA
`804febbdeab7a1c101c6f8a27c2ab2e73e5347ab63d225e8babe4901ec0c8e5b`.
The latter D8 compilation was generated from reviewed source, not extracted
from the signed APK. No claim prior 0.22 DEX code bytes are unchanged.

## Exact selected production source PASS

Local selected commit `6cf9ad3f26fde5bed134ab840fdb143cdd66a192`, exact tree
`138f92a72fa4a4091a1fd039cd8a8a9d9ec3fe4d`. Commit delta54 paths.
All73 actual committed production Android Java source files (773,727 text bytes)
exact names/modes/Git blobs and SHA256 independently checked against final
reviewer's frozen reviewed-source list SHA
`292982ef56030af3b05c30944923efb8a188f5b62042d8559ca085efd89b7a58`.
Manifest committed SHA `f6ded7e155e8bb25296bf76329a24b0b5c1fd4b09b56fabe6fa9016fe68ecfe2`,
exact approved binder SHA `14622d09371a4daacb8f7f9bc9d8493a8d16ef266c28904befefc3e7a6251e22`.
Worker committed released0.22-only schema and implementation byte-unchanged;
no report ingestion for unreleased0.23 or owned diagnostics was enabled.

See `results/final-source-audit.json`, `results/actual-apk-audit.json`,
`results/actual-dex-byte-audit.json`, separate exact `verify-final-sources.py`
and `verify-reviewed-dex.py`. ## Actual Core and canonical rebuild pair PASS

`OpenCoreNativeCore-0.23.0-arm64.zip`: 1,630,938 bytes, SHA256
`f5e1bd6d679044d7e8a1660fba98f827d5c496624c30cc56bc59a809f5626435`.
Exact280 regular deterministic ZIP entries,272 bounded source texts covering
1,807,149 bytes; exact prior245 unchanged plus pinned2 changed and25 additions.
All actual paths, source bytes/modes and Git blob identities independently
checked against selected source commit. Core's preview native exact signed APK;
separate typed ABI24 binary SHA
`69b7ef51aed687e831d659a8806184628df84f5d398d0342a026c655d9dce14a`,
header/license exact old release. Core source metadata and non-device claim
checked against expected previous fields.

Independently fetched actual public remote commit
`9a98a27664ed1f3fda821f0c74c7e83af2b0d9cf` has exactly tree
`138f92a72fa4a4091a1fd039cd8a8a9d9ec3fe4d`, the selected local tree. Separate
reviewer read-only blobless shallow bare repo `FETCH_HEAD` exact public record
and Git objects independently checked by full gate. Both already-completed
canonical A/B source extraction directories distinct, each exact272 files from
Core, no extras/symlinks. Their separate actual native files each **byte-identical**
to shipped native1,456,488B, SHA
`8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1`.
Root ran actual builds; this gate independently checked extracted inputs and
output bytes, not a process invocation attestation. APK/Core pair final gate
exit0. See `results/actual-core-audit.json`. Released package artifact/source
proof complete; no Android installation, phone gameplay, display/FPS or
real hardware performance claim.
