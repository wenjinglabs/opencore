# OpenCore native preview: local cold-update eligibility catalog

This is an **offline release preparation tool** for the existing original
Rust preview cohort, not the separate phone benchmark app. It creates no
Cloudflare resources, R2 objects, endpoint, download, update installation,
network traffic, or user-facing manifest. It does not access credentials or
private signing keys. It emits only local, bounded JSON metadata.

Android's [app update model](https://developer.android.com/google/play/app-updates)
and [signing documentation](https://developer.android.com/studio/publish/app-signing)
describe package identity, signing identity and version ordering. For this
preview we deliberately take the stricter same application ID, exact pinned
single certificate, increasing version code, arm64-v8a, API29 minimum and
target35 policy. This is not a claim that an existing physical device has
that version or signer. Android's normal update/install decision remains the
authority; no uninstall, background install, code loading or permission
request is implemented. A new APK still requires an Android update even when
its native library is unchanged. Existing local benchmark plans are data-only
and are a different contract, never a mechanism for replacing executable code.

## Local inputs and trust

Use two **already independently audited** APK/Core pairs, with their exact
trusted whole-artifact SHA-256, remote source commit and Git tree pins from
their release ledger, plus trusted official Android Build Tools 35 binaries.
Do not derive the pins from an untrusted candidate or self-declared manifest.
Both prior and current whole-byte digests must match before any APK
inspection or archive decompression. The tool verifies both actual APKs'
v3 signature, exact signer and version, SDK, ABI, no declared permissions,
zip alignment, single stored native library and matching Core preview/typed
library bytes and provenance fields. It uses private local APK snapshots,
bounded regular-file reads, safe bounded ZIP members, strict JSON duplicate
detection and exact Core closure metadata; unsafe or mismatched inputs fail
closed. It does not independently reconstruct remote Git trees or reproduce
the native compiler build, nor can it validate a physical phone's installed
package. Continue to use the project's independent `release-audit` and
dual canonical builds before calling this catalog.

Example with operator-provided local inputs, no URLs:

```sh
python -B catalog.py \
  --previous-apk "$PREVIOUS_APK" --previous-core "$PREVIOUS_CORE" \
  --candidate-apk "$CANDIDATE_APK" --candidate-core "$CANDIDATE_CORE" \
  --tools "$TRUSTED_ANDROID_BUILD_TOOLS" \
  --previous-expected-apk-sha256 "$PREVIOUS_APK_SHA256" \
  --previous-expected-core-sha256 "$PREVIOUS_CORE_SHA256" \
  --previous-expected-source-remote-commit "$PREVIOUS_REMOTE_COMMIT" \
  --previous-expected-source-tree "$PREVIOUS_TREE" \
  --expected-apk-sha256 "$CANDIDATE_APK_SHA256" \
  --expected-core-sha256 "$CANDIDATE_CORE_SHA256" \
  --expected-source-remote-commit "$CANDIDATE_REMOTE_COMMIT" \
  --expected-source-tree "$CANDIDATE_TREE"
```

The resulting status is always `offline_candidate_only`, never published or
installed. The catalog is not itself a signature or authorization for an
update service, and a future service/client must separately authenticate the
origin, verify the exact downloaded bytes and signer before user-approved
normal Android installation, enforce monotonic version, and avoid exposing
private artifact locations. Binary dynamic loading and silent update are
outside scope. If permission policy changes, the explicit offline cohort
gate rejects the pair; that is a distinct release decision.

## Actual 0.19.0 → 0.20.0 example

The exact already-signed local pairs passed the catalog with the expected
prior code 19 and candidate 20, same certificate and API29/ARM64 parameters.
Both preview and separate typed-control native binaries are byte-identical;
APK and Core archive hashes differ as expected because the Java feedback UI
and source/version metadata changed. This verifies upgrade *eligibility
inputs*, not in-place installation behavior or data migration on a phone.
See [sanitized offline result](results/actual-019-to-020.json) and
[source SHA-256](results/source.sha256). No APK or Core binary is committed.

```sh
python -B -m unittest -v test_catalog
# Actual signed pair suite also runs when the private fixture root contains
# the two previously verified release artifacts and official SDK tools:
CORE_CATALOG_FIXTURE_DIR=/private/fixture/root python -B -m unittest -v test_catalog
```

The actual fixture test verifies exact pairs, rejects a tampered APK, wrong
Core, rollback/same version, individually wrong previous/candidate pins,
duplicate or malformed manifests, mismatched digest/ABI/provenance, unsafe
ZIP paths, symlink/FIFO inputs and unapproved archive members. Neither the
test suite nor catalog contacts an endpoint, installs an APK or claims
mobile performance.
