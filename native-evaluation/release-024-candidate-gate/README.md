# Independent 0.24 candidate signed APK/Core gate

Separate source-only audit preparation over exact signed 0.23 release and exact
reviewed 0.24 editable-interactive UI. No production source edit, signing,
publication, real phone installation, deployment, new Worker schema/report kind
or endpoint. No Minecraft/modpack, Android device performance or FPS claim.

## Verified source and independent pre-sign byte proof

Prior signed 0.23 APK SHA
`7af1a81561bfb30dfe54951ca1c1cb3e3e2df479a70108a608b78abf0ef61467` and
Core SHA `f5e1bd6d679044d7e8a1660fba98f827d5c496624c30cc56bc59a809f5626435`.
The actual unchanged ARM64 native1,456,488B SHA
`8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1`,
exact100 JNI exports/prototypes, four 16KiB PT_LOAD and dependencies. Prior
Core's 272 native source paths and Git modes/bytes all exactly matched frozen
0.24 stage; unchanged separate typed ABI24 and existing native source closure.

`run-prep.sh EXACT_STAGE SOURCE_REPO OLD_APK OLD_CORE SDK_TOOLS NEW_OUT` with
`ANDROID_JAR` exact SDK35 builds an isolated independent Java source snapshot
from frozen review pins, then SDK Java8 and D8 `--release --min-api 29`, and
manifest-only AAPT2. Actual independent pre-sign DEX **692,564B** SHA
`c1c71dc422af6fb27340643749abe42c91f859ba82e3bf020e80318e14e5f638` is
byte-identical to separate reviewer independent compilation from same composed
sources. Not derived from signed package. Exact 642 class descriptors, all old
617 retained, +25 reviewed additions / 0 removed; exact100 old native JVM
signatures unchanged. Pin all three descriptor lists, no namespace-only
approval. Added root exact EditableScene3DInteractiveTicker or exact reviewed
nested class/lambda of changed existing editable Activity/Session; no host,
test, new process/cold/owned diagnostics helper. Source review list SHA
`58aedcd2ff874e17eeb883a766ab1b6d57a6e31dd1bf2249572552625ad73bb7`,
added list SHA `83c559cfc8484f71ce836bfa3134dff56d53b1857b5f8d72f10859c126afbf2b`,
removed empty SHA `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`,
full list SHA `628bdaa38bfe1b3ad478dc38ccf16c3553e7b53698b4984c11ba7da4ed2c6dc6`.
Use separately frozen `../release-024-class-allowlist/` source review lists.

Actual selected production local source commit
`1a5dddcc6409fbf554b2bb191ff3b97c6248fff4`, tree
`808b76277d5652da8545c21bf9bcb6b219698bb0`,37 changed paths. Independently
verified all74 exact committed Java source blobs, names/modes and SHA bytes
799,841B; unchanged binder and release Worker. The version-only source manifest
SHA `6114c0c7247b639a8426bd9bad7163aca010b5ef66519fc0e69c38bc2c66af12` and
binary AXML typed tree validated against exact signed .23, changing only
versionCode24/versionName0.24.0. Eight prior Activities unchanged sole Launcher
export, zero permissions, SDK29/35/old app security policies. No new Activity.

Seven hostile test groups pass, including actual AAPT2 malformed permission/
exported manifest binary, hostile typed full manifest (versions/SDK/app policy,
additional component/configChanges type), actual independent DEX valid and
mutations missing/extra/native prototype/host helper/unreviewed new root,
checksum, exact pin failure including rehashed unreviewed add/remove list,
Core changed source/mode/extra/native/typed/README refusal, staged Worker future
literal rejection. Synthetic malicious artifacts are not signed/shipped APKs.

## Exact released .23 Worker stays unchanged, actual .24 rejected

`run-ingress.sh REVIEWED_024_STAGE VERIFIED_023_HOST NEW_OUT` verifies exact
74 source list, released .23 schema
`4734a5c30cef987cf57a198cfc25f5b41116ee04f70597cfb9780240e7faf1dd`,
unchanged Worker handler `c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc`
and migration `91980b1815290c4ac585e70fdecacd3d398b72f4fb1b3709bb6210cb9cad26f3`.
No proposed .24 allowlist until release signoff. Existing exact0.23 host JNI
DSO (native unchanged; host pbuffer only), actual staged Java fixtures and
actual corpus for each version prior0.23/candidate0.24 generated: 1 snapshot,
8 replay modes,14 exact coded feedback/crash,6 actual host replay reports
(two repeats of three plans),95 actual corpus assertions/version and exact
per-step pixel traces, local strict digest/count parser verified. No fabricated
phone measurement or actual user report. Local Worker direct function calls
on ephemeral SQLite accepts29 prior0.23 +29 exact duplicates. Rejects all29
actual candidate0.24,29 future0.25,117 mismatch/malformed versions,75 direct
report-payload refusals. Rejects actual prior valid+invalid owned window report
raw or wrapped/relabelled attempts252 and actual synthetic `PhoneProcessBoundary`
local report raw/wrapped/relabelled attempts28, even when relabelled as legacy
kind and version. Every rejected request no DB operation; row count unchanged,
disabled status503. No outbound network, no actual telemetry, no deployment.

## Actual signed APK/Core after packaging (final pair PASS)

Gate `apk` requires prior signed exact artifacts, actual candidate approved hash,
SDK official apksigner/zipalign/aapt2, reviewed exact descriptor/source list
paths/pins, selected local commit and tree. Checks actual new APK exact byte
hash before/after tools, v3 same signer certificate/public key, all eight APK
members and license bytes, only one arm64 DSO and one DEX, uncompressed native
16KiB local offset, identical native bytes/deps/old typed ABI, DEX *entire byte*
match independent reviewed composed D8. Old100 prototypes exact. Full AXML and
all74 actual Git blobs/modes/source hashes exact. No release on generic class
prefix or locally rehashed unreviewed list. The final `.24` Core must retain
prior280 entries and exact272 text source files/bytes/modes, previous typed ABI24,
header/license/native bytes, exact README version-only and manifest version/APK/
source-tree metadata. `core` additionally needs actual exact approved Core SHA,
actual independent public read-only bare fetched Git remote commit/tree and
canonical distinct extracted A/B native rebuild dirs (`A/source`, `B/source`,
`A-out`, `B-out`). No network fetch, signing or build performed by gate; root
provides actual verified objects and builds. Gate compares actual outputs and
inputs, not process invocation attestation. See `gate.py apk --help` and
`gate.py core --help`. The actual signed .24 APK/Core, exact source/tree and canonical A/B have now
passed the full independent gate. See `FINAL-AUDIT.md` and
`results/actual-core-audit.json`. No phone or new telemetry claim.
