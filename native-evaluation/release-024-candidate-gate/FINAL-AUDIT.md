# Actual 0.24 signed APK and exact committed source audit

Independent read-only Dot cloud verification after definitive signed artifact
available. No production edit, signing, publishing, device install, Worker
schema/deploy update, physical Android/phone performance or gameplay claim.

Actual `OpenCoreVoxelPreview-0.24.0-arm64.apk`1,794,663 bytes SHA256
`094d43352c5c072d3221261594df71136cb8f6138b35a1a997a087c6e439ae36`.
Official apksigner V3 exact same prior signer certificate
`d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`
and public key. Actual apk native zip `STORED` offset311296 aligned16KiB;
zipalign and official zero permission checks passed, old/new hashes rechecked
after tools. Exact prior eight APK members, one DEX and one arm64 DSO.
Full typed AXML equals exact prior .23 except version24/0.24.0, same eight
Activities, sole Launcher exported, SDK29/35. License bytes unchanged.

Actual signed `classes.dex`692,564 bytes **byte-identical** to two independent
reviewed source D8 compiles, SHA
`c1c71dc422af6fb27340643749abe42c91f859ba82e3bf020e80318e14e5f638`.
Exact642 class names (+25 approved and0 removed from prior617), no host/test/
new diagnostics helpers; all100 prior static native JVM prototypes unchanged.
Actual ARM64 native1,456,488 bytes and all ELF exports/deps/alignments exactly
same signed .23 binary SHA
`8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1`.
Four16KiB PT_LOAD, no host additions, old binder unchanged.

Selected actual local source commit `1a5dddcc6409fbf554b2bb191ff3b97c6248fff4`,
exact tree `808b76277d5652da8545c21bf9bcb6b219698bb0` and37-path commit delta.
All74 actual committed production Java files 799,841 text bytes exactly
match independently reviewed source SHA list
`58aedcd2ff874e17eeb883a766ab1b6d57a6e31dd1bf2249572552625ad73bb7`
and verified Git blobs/names/modes. Manifest exact committed source SHA
`6114c0c7247b639a8426bd9bad7163aca010b5ef66519fc0e69c38bc2c66af12`.
Released `.23` Worker schema/handler/migration remains byte-identical;
prior `.23` local positive controls and all actual candidate `.24`, future,
owned/process or version-mismatched reports denied locally, no DB binding
operations for rejects. No actual new telemetry kind enabled.

See `results/actual-apk-audit.json` and `results/final-source-prep.json`.
## Actual signed pair/Core and source proof PASS

Actual Core `OpenCoreNativeCore-0.24.0-arm64.zip`1,630,942 bytes SHA256
`7cbdb3dc96cfecca995b4a9bf0ca22128b64045c1c6fa7879b01d2cf68ad9834`.
Exactly280 deterministic regular ZIP entries, all272 native source texts
(1,807,149B) unchanged from prior signed .23 byte-for-byte and exact modes.
All272 actual committed Git source blobs/modes independently verified; Core
preview native exact unchanged signed APK; separate typed ABI24 SHA
`69b7ef51aed687e831d659a8806184628df84f5d398d0342a026c655d9dce14a`,
header and licenses unchanged. Core README exact version-only text and manifest
exact version/APK/source commit/tree metadata; previous native/typed hashes
unchanged, no new hardware claims.

Reviewer independently performed read-only public bare depth1 fetch exact
remote commit `3853c6fab0449f87758a3fe735b765ec831a0903`, actual common tree
`808b76277d5652da8545c21bf9bcb6b219698bb0`. Full independent gate checked bare
FETCH_HEAD public GitHub record and those objects against exact local selected
commit/tree. Both canonical extracted A/B build source directories distinct,
272 exact source files per dir, no symlinks/extras. Both actual output native
files1,456,488B byte-identical signed APK/Core and previous version native
SHA `8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1`.
Root executed actual builds; this audit verifies exact input/output and
separate directories, not process attestation. Full signed pair gate exit0;
see `results/actual-core-audit.json`. Artifact/source release proof complete,
no phone hardware deployment or performance claim. Existing Worker released
.23 remains unchanged and disabled config; no .24/new metrics admission.
