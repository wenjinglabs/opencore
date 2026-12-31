#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Uses caller-authorized private test key. Never prints the password.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
: "${TOOLS:?verified SDK root}" "${NATIVE_SO:?built arm64 library}"
: "${KEYSTORE:?existing test key}" "${BENCH_KS_PASS:?private password}"
: "${EXPECTED_SIGNER_SHA256:?installed signer digest}"
test -f "$KEYSTORE"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
export OUT="$out"
pkg="$root/package.sh"
reject() {
    if "$@" > "$out/rejected.log" 2>&1; then
        echo "FAIL unexpected signing success" >&2; exit 1
    fi
}
reject env -u EXPECTED_SIGNER_SHA256 -u ALLOW_NEW_TEST_SIGNER bash "$pkg"
grep -q 'Set EXPECTED_SIGNER_SHA256' "$out/rejected.log"
reject env KEYSTORE="$out/absent.p12" ALLOW_NEW_TEST_SIGNER=1 bash "$pkg"
grep -q 'Original signing key unavailable' "$out/rejected.log"
test ! -e "$out/absent.p12"
bad="$(printf '0%.0s' {1..64})"
if [[ "${EXPECTED_SIGNER_SHA256,,}" == "$bad" ]]; then bad="$(printf '1%.0s' {1..64})"; fi
reject env EXPECTED_SIGNER_SHA256="$bad" bash "$pkg"
grep -q 'APK signer mismatch' "$out/rejected.log"
test ! -e "$out/signing.txt"
if compgen -G "$out/*.apk" >/dev/null; then echo "FAIL unexpected APK"; exit 1; fi
bash "$pkg" > "$out/success.log" 2>&1
grep -q 'Number of signers: 1' "$out/signing.txt"
grep -qi "Signer #1 certificate SHA-256 digest: $EXPECTED_SIGNER_SHA256" "$out/signing.txt"
compgen -G "$out/OpenCoreVoxelPreview-*-arm64.apk" >/dev/null
echo "PASS update signing gate: unpinned/missing-key/wrong-signer rejected, pinned APK accepted"
