# OpenCore 0.26 Next same-package update gate (source-only WIP)

This gate is for the **already separate** `io.opencore.voxelpreview.next`, labeled `OpenCore Voxel Preview Next (Test)`. 0.25 Next is an actual signed artifact. Unlike the 0.25 first side-by-side installation, 0.26 is planned as an ordinary Android installer update to the same `.next` app, monotonically increasing versionCode 25→26. Both the certificate and public key must be the exact previously verified 0.25 Next signer. Do not use the original app ID, create a replacement key, uninstall either APK, transfer saves, or treat this as an update to the original 0.24 app. Android normally retains same-app private files on a successful same-signer update; actual on-phone install and save continuity are **not tested**. 0.24 original remains the separate fallback; its package and signature are not modified.

No signing, private key, new APK, installation, permission, auto-update, migration, network call, or Worker change is authorized by this source checkpoint. Worker released `.24` admission remains pinned; `.25` and `.26` candidate reports and diagnostics remain unsupported by ingress. A later release requires independent final source/DEX review, exact committed source/tree, explicit authorization for any build/signing, and actual signed artifact checks. No default review record is included. The `stage` command only copies reviewed exact Java and manifest into a fresh private directory. The `signed` command only reads and verifies a future actual signed artifact; it does not sign or modify it. Hostile tests include an intentionally authored fake metadata record solely to prove refusal of wrong package/version/cert/key; this is not a real review.

## Actual prior artifact pins

- Original `.24` APK094d43352c5c072d3221261594df71136cb8f6138b35a1a997a087c6e439ae36, Core7cbdb3dc96cfecca995b4a9bf0ca22128b64045c1c6fa7879b01d2cf68ad9834, verified via exact frozen prior `.25` gate.
- Next `.25` APK 2,261,607B, SHA256 `8adf7c93378814772dbab601eb2548287f2ae6eb3ccba0f8a66355f69d0ab341`; Core 1,965,437B, SHA256 `6ff671a84234a031c35ff4f8f2937b52b98cc6cbf7213636277c3d809833d6d9`. Both verified distinct from original fallback, exact metadata, source closure and typed ABI24.
- Next public signer certificate SHA256 `76d9f28219d48c2fb774df4626fcba9113947253f15f29bb505d951d49ad36cf`; public key SHA256 `c83f3423fe08536251276eb4d8b4bf039abf3187bcff5b6224541a0bb2db4dfc`. Only this exact pair is allowed for a future `.26` signed APK. These are public fingerprints, not private credentials.
- Selected unchanged native 1,873,544B SHA256 `8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643`, independently built exact A/B, all 331 source files and ordered modes equal prior Core (44 executable). 126 exact JVM native prototypes and JNI symbols unchanged, single arm64 DSO; API29, target35, 4 load segments 16KiB alignment. Prior exact 724 classes and 87 Java files.

## Provisional source scope

The original-ID source manifest is *exactly* old `.25` plus two version tokens. `next-manifest.provisional.xml` is its exact deterministic `.next` transform, equivalent to the previous Next source with only version 26, name 0.26.0 changed. All nine fully qualified Activity names and the original `io.opencore.voxelpreview` JVM/JNI namespace remain unchanged (sole exported launcher; permissions none). Source preflight expects exactly 88 Java files (prior87+`FiniteScene3DInteractiveTicker`), with only four older source roots changed: `FiniteScene3DManualActivity`, `FiniteScene3DManualSession`, `ManualFeedback`, `FeedbackPanel`. The actual final DEX and exact classlist are not inferred from package prefixes. A later independent review must bind every source byte, actual full DEX/classlist, old 724 descriptors, all 126 prototype descriptors and exact native closure/modes/exports/commit tree. Candidate source shape alone is not approval. Exact review hash and actual full Git/D8 proof are mandatory for stage or signed gate.

## Run source-only checks

Use prior approved local read-only artifacts, explicit tools, independent already-built native A/B and a local candidate Java stage. The preflight reads actual signed `.24/.25` and verifies the prior official signer, alignment, zero permissions and unchanged bytes. The manifest-only AAPT2 probes include only binary manifest/resources and are intentionally **non-installable**. No full APK compilation, signing, or install occurs. The actual stage result is in `results/preflight.json`; `results/manifest-gate.json` records the tests. Example from project working scratch:

```sh
python3 -B native-evaluation/release-026-next-update-gate/test_gate.py \
  --old24-apk <exact-0.24-original.apk> --old24-core <exact-0.24-core.zip> \
  --prev-apk <exact-0.25-Next.apk> --prev-core <exact-0.25-Next-core.zip> \
  --tools <SDK35/build-tools> --jar <SDK35/android.jar> \
  --native <canonical-A.so> --native-rebuild-b <independent-canonical-B.so> \
  --native-stage <exact-mode-correct-native331-stage> --android <version26-original-ID-stage>
```

`gate.py preflight` takes the same paths except `--jar` (not needed), with optional `--android`. Future `stage` additionally needs `--repo`, `--review`, `--review-sha`, `--java-list`, `--out`; `signed` additionally needs `--apk`, `--apk-sha`, `--classlist`. No final review record is created here; malformed/missing/old or wrong .next version/signer records fail closed. The separate `signed` gate requires exact future reviewed DEX bytes, full source and native matches, binary manifest typed equality to signed .25 apart from the two version fields, official same-signer v3 and public key, 16KiB archive alignment, prior artifacts unchanged. This does not constitute remote source-tree approval; the parent requires separate independent public commit/tree verification before build/signing. No existing user data is read/written by these source checks.
