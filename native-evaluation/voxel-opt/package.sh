#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
: "${TOOLS:?verified SDK and NDK root}"
: "${NATIVE_SO:?linked ARM64 Rust GLES3 shared library}"
: "${KEYSTORE:?private disposable test key}"
: "${BENCH_KS_PASS:?signing password in environment}"
# Existing installs accept updates only from the original signer. A caller
# building a separate first-install test may explicitly opt out of the pin.
EXPECTED_SIGNER_SHA256="${EXPECTED_SIGNER_SHA256:-}"
ALLOW_NEW_TEST_SIGNER="${ALLOW_NEW_TEST_SIGNER:-0}"
if [[ ! "$EXPECTED_SIGNER_SHA256" =~ ^[0-9a-fA-F]{64}$ && "$ALLOW_NEW_TEST_SIGNER" != 1 ]]; then
    echo "Set EXPECTED_SIGNER_SHA256 to the installed APK certificate digest, or explicitly opt into a separate test signer." >&2
    exit 2
fi
if [[ -n "$EXPECTED_SIGNER_SHA256" && ! "$EXPECTED_SIGNER_SHA256" =~ ^[0-9a-fA-F]{64}$ ]]; then
    echo "Malformed EXPECTED_SIGNER_SHA256" >&2; exit 2
fi
if [[ ! -f "$KEYSTORE" && ( "$ALLOW_NEW_TEST_SIGNER" != 1 || -n "$EXPECTED_SIGNER_SHA256" ) ]]; then
    echo "Original signing key unavailable; refusing to silently create an incompatible update." >&2; exit 2
fi
TOOLS="$(realpath "$TOOLS")"; NATIVE_SO="$(realpath "$NATIVE_SO")"
OUT="${OUT:-$ROOT/build}";mkdir -p "$OUT";OUT="$(realpath "$OUT")"
B="$TOOLS/sdk/build-tools";JAR="$TOOLS/sdk/android.jar"
VERSION="$(python3 - "$ROOT/android/AndroidManifest.xml" <<'PYVER'
import re, sys, xml.etree.ElementTree as ET
root = ET.parse(sys.argv[1]).getroot()
ns = "{http://schemas.android.com/apk/res/android}"
version, code = root.attrib.get(ns+"versionName", ""), root.attrib.get(ns+"versionCode", "")
if not re.fullmatch(r"[0-9]+(?:\.[0-9]+){2}", version) or not re.fullmatch(r"[1-9][0-9]{0,9}", code) or int(code) > 2100000000:
    raise SystemExit("Expected numeric semantic versionName and positive versionCode")
if root.attrib.get("package") != "io.opencore.voxelpreview":
    raise SystemExit("Unexpected package ID")
print(version)
PYVER
)"
ARTIFACT="$OUT/OpenCoreVoxelPreview-$VERSION-arm64.apk"
NDK="$TOOLS/sdk/ndk/toolchains/llvm/prebuilt/linux-x86_64"
TMP="$(mktemp -d "$OUT/package.XXXXXXXX")";trap 'rm -rf "$TMP"' EXIT
mkdir -p "$TMP/classes" "$TMP/dex"
mapfile -d '' src < <(find "$ROOT/android/src" -name '*.java' -type f -print0)
test "${#src[@]}" -gt 0
"$TOOLS/javac" -source 8 -target 8 -classpath "$JAR" -encoding UTF-8 -d "$TMP/classes" "${src[@]}"
mapfile -d '' classes < <(find "$TMP/classes" -name '*.class' -type f -print0)
"$B/d8" --release --min-api 29 --lib "$JAR" --output "$TMP/dex" "${classes[@]}"
"$B/aapt2" link -I "$JAR" --manifest "$ROOT/android/AndroidManifest.xml" -o "$TMP/base.apk"
python3 - "$TMP" "$ROOT/native" "$TOOLS" "$NATIVE_SO" <<'PY'
import pathlib,sys,zipfile
tmp,native,tools,so=map(pathlib.Path,sys.argv[1:])
with zipfile.ZipFile(tmp/"base.apk","a") as z:
 z.write(tmp/"dex/classes.dex","classes.dex",compress_type=zipfile.ZIP_DEFLATED)
 z.write(so,"lib/arm64-v8a/libvoxelpreview.so",compress_type=zipfile.ZIP_STORED)
 z.write(native/"LICENSE-OpenCore-Apache-2.0","assets/license/LICENSE-OpenCore-Apache-2.0",compress_type=zipfile.ZIP_DEFLATED)
 rust_std=tools/"unpacked/rust-std-1.97.0-aarch64-linux-android"
 for n in ("LICENSE-APACHE","LICENSE-MIT"):
  z.write(rust_std/n,"assets/license/Rust-"+n,compress_type=zipfile.ZIP_DEFLATED)
 z.write(tools/"rust/share/doc/rust/COPYRIGHT-library.html","assets/license/Rust-COPYRIGHT-library.html",compress_type=zipfile.ZIP_DEFLATED)
PY
"$B/zipalign" -P 16 -f 4 "$TMP/base.apk" "$TMP/aligned.apk"
if [[ ! -f "$KEYSTORE" ]]; then
 umask 077
 keytool -genkeypair -keystore "$KEYSTORE" -storetype PKCS12 -storepass:env BENCH_KS_PASS -keypass:env BENCH_KS_PASS -alias voxel-preview -keyalg RSA -keysize 2048 -validity 3650 -dname "CN=OpenCore Original Voxel Test" >/dev/null
fi
"$B/apksigner" sign --ks "$KEYSTORE" --ks-key-alias voxel-preview --ks-pass env:BENCH_KS_PASS --key-pass env:BENCH_KS_PASS --min-sdk-version 29 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$TMP/signed.apk" "$TMP/aligned.apk"
"$B/apksigner" verify --verbose --print-certs "$TMP/signed.apk" > "$TMP/signing.txt"
ACTUAL="$(sed -n 's/^Signer #1 certificate SHA-256 digest: //p' "$TMP/signing.txt")"
if [[ -n "$EXPECTED_SIGNER_SHA256" ]]; then
    if [[ "${ACTUAL,,}" != "${EXPECTED_SIGNER_SHA256,,}" ]]; then
        echo "APK signer mismatch; refusing to publish incompatible update." >&2; exit 2
    fi
fi
grep -qx 'Number of signers: 1' "$TMP/signing.txt"
"$B/zipalign" -c -P 16 4 "$TMP/signed.apk"
"$B/aapt2" dump permissions "$TMP/signed.apk" > "$TMP/permissions.txt"
"$B/aapt2" dump badging "$TMP/signed.apk" > "$TMP/badging.txt"
"$NDK/bin/llvm-readelf" -h -l -d --dyn-syms "$NATIVE_SO" > "$TMP/elf.txt"
# Audit the actual signed bytes, before publishing the APK. The same pin is
# supplied in updates; a separately authorized first-install key uses its
# newly observed digest. The audit is intentionally ARM64/offline specific.
python3 -B "$ROOT/release-audit/audit.py" --apk "$TMP/signed.apk" \
    --native "$NATIVE_SO" --tools "$TOOLS" --signer "$ACTUAL" > "$TMP/audit.json"
# Do not overwrite previously verified metadata on a signing/verification failure.
for metadata in signing.txt permissions.txt badging.txt elf.txt audit.json; do
    mv "$TMP/$metadata" "$OUT/$metadata"
done
mv "$TMP/signed.apk" "$ARTIFACT"
sha256sum "$ARTIFACT"
