# Independent prospective 0.26 Next update source and DEX allowlist

Source-only pre-signing checkpoint. This is not a final
`approved-review.json`, a signed artifact, or approval to sign, publish,
install, migrate, or access a key. Final actual composed Git commit/tree,
independent public remote observation and signed artifact audit remain
required. The exact already delivered .25 Next test app and original
.24 fallback remain immutable.

## Exact reviewed source composition

The signed .25 Next APK SHA-256 is
`8adf7c93378814772dbab601eb2548287f2ae6eb3ccba0f8a66355f69d0ab341`;
the related exact Core SHA-256 is
`6ff671a84234a031c35ff4f8f2937b52b98cc6cbf7213636277c3d809833d6d9`.
All prior reviewed 87 Java source hashes are pinned by the .25
allowlist SHA-256
`2d09a9f81e8bee731d1be4f7478875ff62a5471d1ae2315853dbe4ca2c716308`.

New source candidate is the independently reviewed finite-continuous
token-latch composition, inventory SHA-256
`ae3c6edb36c889e60704bd06b208c6f978d9491da7fcd8736ea1dad4ef1d96c0`,
plus the reviewed prospective-version overlay, inventory SHA-256
`caf240064638ab31b84030f36c15060a7efd799d020a6a2f25f7723cba7704a2`.
Exactly one added Java source `FiniteScene3DInteractiveTicker.java`
(SHA-256 99c5cfdd0a5ebe961ec0914512a64bc47038138f05a946ab3dfcf56e4bb80f2a),
and exactly four existing replacements:
`FiniteScene3DManualActivity.java` (692f6eaddb0055a76916a626538b3edc7fdca3a1b08a39c67efc1a3b4184bb41),
`FiniteScene3DManualSession.java` (78db0f7702548e037030e9b1490c72cb97d290f5eaa03f8497215da2bd57179f),
`ManualFeedback.java` and `FeedbackPanel.java` (only prospective .26
local version policy/label and preserved prior .25 local support).
The other 83 prior Java source bytes remain exact. The complete independent
88-root hash list is relative to `voxel-opt/android/src`.

The original-ID source manifest changes only versionCode 25→26 and
versionName 0.25.0→0.26.0. It remains relative-component
`io.opencore.voxelpreview`, SHA-256
`4511f80cb83d542029d9b86e18423dac51be11ea1519822bb52e849a04c3101a`.
The exact separately derived Next XML keeps prior
`io.opencore.voxelpreview.next` app ID, label Next (Test), all
fully qualified existing JVM component names and nine Activity policies,
with only version tokens changed. SHA-256
`20cc7c7b63b41f87ff5c544f09d0cf70017d9c8c322a62207327c50719ce6bef`.
Both distinct source pins recorded. The update gate independently
compares the entire typed compiled manifest and exact AXML/resource bytes.
No permission, activity/export change, original-app upgrade, installer,
or migration route.

Current released .24 Worker schema
`6745e999e62511ddfec046bf3f1deb8d35c270b85d19853f2624b9577fd48cb1`,
handler
`c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc`,
and migration
`91980b1815290c4ac585e70fdecacd3d398b72f4fb1b3709bb6210cb9cad26f3`
remain exact. Both .25 and .26 remain local-only receiver-denied;
existing actual PackageInfo-derived version producers unchanged.
Continuous finite interaction is explicit opt-in, bounded one chain,
no automatic craft/edit/save/commit/transport. No network.

## Independent actual compile and DEX comparison

Fresh JDK21/SDK35 Java8-target compilation of all sorted 88 source
paths, followed by D8 `--release --min-api 29 --lib android.jar` from
sorted compiled class paths, produced one 819,488-byte DEX:
`ac1b51a08d35681095ce543bf432308712b4234cae81c3a105fd082118ce9566`.
Independently derived descriptor set: all prior 724 classes retained,
25 additions (749 total), no removals; additions solely the reviewed
finite ticker or finite Activity/Session nested/synthetic classes,
no new authority/observer/test/diagnostic namespace. Complete native
symbol→JVM-prototype map exact byte-identical prior 126, no additions or
removals. The prior native build is unchanged, exact SHA-256
`8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643`.

The final source/DEX provenance gate accepted these independently
generated exact lists. Do not derive an approved list from a later
candidate APK. Evidence is `source-dex-proof.json` and exact list hashes;
no compiled binaries here.

Any later signed .26 update must reuse the exact previous .25 Next
public certificate SHA-256
`76d9f28219d48c2fb774df4626fcba9113947253f15f29bb505d951d49ad36cf`
AND public key SHA-256
`c83f3423fe08536251276eb4d8b4bf039abf3187bcff5b6224541a0bb2db4dfc`
with same distinct package, not a new signer or the old original-app
signer. This is a public expected identity pin only, not evidence of
actual .26 signing. No private key was accessed. No installation,
Android runtime, data retention/migration guarantee, phone performance,
physical display, power, or Minecraft compatibility claim.
