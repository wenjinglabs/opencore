# Independent prospective 0.25 Next source and DEX allowlist

Source-only checkpoint, **not package approval or a committed-source
review record**. Derived independently from the exact reviewed versioned
original-ID 87-file Java source stage, before any APK assembly/signing.
No APK, DEX binary, signing key, phone result, installation, or network
deployment is included. A final review record must bind the actual
composed Git commit/tree, separately verified public remote tree,
selected native closure and actual final test evidence after integration.

## Source boundary

Compared all 120 regular stage files with the previous independently
reviewed finite Activity composition, whose exact gate SHA-256 is
`aae652416bb061ffe2a6550f2e66436189e196ef69b4a4f69f99fc5504cc1d51`
and result inventory SHA-256 is
`3ddda0ce4773f54d15799c21476a87121dfce601e34f28d7ce3b9643a5688152`.
Verified the signed 0.24 baseline Java list
`58aedcd2ff874e17eeb883a766ab1b6d57a6e31dd1bf2249572552625ad73bb7`
plus the reviewed finite gate's exact 13 additions and two replacements.
The prospective 0.25 overlay changes exactly three files from that
finite composition:

* `AndroidManifest.xml` changes only versionCode 24→25, versionName
  0.24.0→0.25.0; the original app ID, nine Activity declarations,
  relative component names, existing configuration and sole exported
  Launcher are unchanged by the version overlay. SHA-256:
  `9934ea07bcecb91ea5c7fc206cae3420dd2f243563079e95f75dcd1c53271701`.
* `ManualFeedback.java` admits exact prospective local 0.25.0 and
  retains prior 0.24.0 as supported; SHA-256
  `115e7e68b4737d12a7fab21a09372c848d15281758ec2cb40ba246f6b54b82b3`.
* `FeedbackPanel.java` updates only the prospective copy-only label;
  SHA-256
  `8cbb3e1cf198d319d9e4bc4e0d54e5e24bcd928c0c611744c86698476aa74025`.

The other 85 Java roots are byte-identical. Actual version is read
from the installed package in the existing feedback, benchmark plan,
streaming and main/launcher report paths; no new old-version disguise
or transport authorization. Complete source hashes relative to
`voxel-opt/android/src` are in `reviewed-sources.sha256`.

The separately reviewed Next manifest transform produces
`io.opencore.voxelpreview.next` with fully qualified existing
`io.opencore.voxelpreview` JVM components, label
OpenCore Voxel Preview Next (Test), 0.25.0, and a ninth internal finite
Activity. Its provisional XML SHA-256 is
`a835c4eaef4bd1d7594328007708ae68296f085b2d1047ec06b020faf5a41a72`.
The Next gate compares the complete typed manifest against the signed
0.24 manifest with only reviewed differences and checks no permissions,
not just an app-id string. No original signing/update/migration is
authorized by this source checkpoint.

Released Worker source is unchanged: schema
`6745e999e62511ddfec046bf3f1deb8d35c270b85d19853f2624b9577fd48cb1`,
handler
`c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc`,
migration
`91980b1815290c4ac585e70fdecacd3d398b72f4fb1b3709bb6210cb9cad26f3`.
0.25 is prospective locally and is not admitted by this exact released
0.24 Worker. No new report kinds, network sends or automatic uploads.

## Independent compiler and binary parser evidence

Fresh JDK21 / SDK35 Java8 target compile, all 87 sources in sorted
path order, then D8 `--release --min-api 29 --lib android.jar` from all
sorted compiled class paths, produced one actual 798,804-byte DEX,
SHA-256
`27d151747072563d92b7bc2d7375af06ae7aa3ab02b4c343731bb9f346178d07`.
No transformed app ID is encoded into the Java package names.

The independently reviewed binary parser checked this DEX against the
exact signed 0.24 fallback APK
`094d43352c5c072d3221261594df71136cb8f6138b35a1a997a087c6e439ae36`.
All prior 642 class descriptors are retained. Exactly 82 additional
descriptors belong to the reviewed finite and shared Launcher/Gate
roots; total 724, no removals, no new helper namespace or test/fixture/
diagnostics classes. The full and added lists also match the prior
independent finite 0.24-version source compile byte-for-byte. The
complete symbol-to-JVM-prototype map has 126 exact static native
methods: old 100 unchanged plus the reviewed finite 26, no namespace
rewrite. Full map `native-descriptors.json`. The Next source and DEX
provenance gates pass using these freshly derived exact lists. Their
hashes, DEX byte count, and manifest SHA appear in
`source-dex-proof.json`.

Use these exact pins for subsequent independent signed-package
comparison; never regenerate approved lists from the eventual APK.
This checkpoint is not `approved-review.json`: final source commit
and independently observed public remote tree, host/offline gates,
selected separate A/B native, distinct approved signer, actual signed
package and final Core archive remain separate checks. No Android
runtime, physical installation, ARM speed, battery or full Minecraft
compatibility claim.
