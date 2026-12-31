#!/usr/bin/env bash
# Package independently compiled ARM64 renderer microbenchmark. Offline, no assets except notices.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
: "${TOOLS:?verified Android SDK, NDK and Rust directory}"
: "${NATIVE_SO:?ARM64 shared library}"
: "${KEYSTORE:?private disposable test signing key, outside source tree}"
: "${BENCH_KS_PASS:?password supplied securely in environment}"
TOOLS="$(realpath "$TOOLS")"
NATIVE_SO="$(realpath "$NATIVE_SO")"
OUT="${OUT:-$ROOT/build}"; mkdir -p "$OUT"; OUT="$(realpath "$OUT")"
B="$TOOLS/sdk/build-tools"; JAR="$TOOLS/sdk/android.jar"
NDK="$TOOLS/sdk/ndk/toolchains/llvm/prebuilt/linux-x86_64"
JAVAC="$TOOLS/javac"
for f in "$JAVAC" "$B/aapt2" "$B/d8" "$B/zipalign" "$B/apksigner" "$NDK/bin/llvm-readelf"; do test -x "$f" || { echo "Missing executable $f" >&2; exit 1; }; done
TMP="$(mktemp -d "$OUT/package.XXXXXXXX")"
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$TMP/classes" "$TMP/dex"
mapfile -d '' SRC < <(find "$ROOT/android/src" -type f -name '*.java' -print0)
test "${#SRC[@]}" -gt 0
"$JAVAC" -source 8 -target 8 -classpath "$JAR" -encoding UTF-8 -d "$TMP/classes" "${SRC[@]}"
mapfile -d '' CLASS < <(find "$TMP/classes" -type f -name '*.class' -print0)
"$B/d8" --release --min-api 29 --lib "$JAR" --output "$TMP/dex" "${CLASS[@]}"
"$B/aapt2" link -I "$JAR" --manifest "$ROOT/android/AndroidManifest.xml" -o "$TMP/base.apk"
python3 - "$TMP" "$ROOT/native" "$TOOLS" "$NATIVE_SO" <<'PY'
import pathlib, sys, zipfile, hashlib
tmp,native,tools,so=map(pathlib.Path,sys.argv[1:])
expected={"LICENSE-Starling-MIT":"b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df",
          "THIRD_PARTY_NOTICES.md":"7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a"}
for f,h in expected.items():
    if hashlib.sha256((native/f).read_bytes()).hexdigest()!=h: raise ValueError("Wrong pinned notice: "+f)
with zipfile.ZipFile(tmp/"base.apk","a") as z:
    z.write(tmp/"dex/classes.dex","classes.dex",compress_type=zipfile.ZIP_DEFLATED)
    z.write(so,"lib/arm64-v8a/librendererbench.so",compress_type=zipfile.ZIP_STORED)
    for name in (*expected,"LICENSE-OpenCore-Apache-2.0"):
        z.write(native/name,"assets/license/"+name,compress_type=zipfile.ZIP_DEFLATED)
    rust_std=tools/"unpacked/rust-std-1.97.0-aarch64-linux-android"
    for name in ("LICENSE-APACHE","LICENSE-MIT"):
        z.write(rust_std/name,"assets/license/Rust-"+name,compress_type=zipfile.ZIP_DEFLATED)
    copyright=tools/"rust/share/doc/rust/COPYRIGHT-library.html"
    z.write(copyright,"assets/license/Rust-COPYRIGHT-library.html",compress_type=zipfile.ZIP_DEFLATED)
PY
"$B/zipalign" -P 16 -f 4 "$TMP/base.apk" "$TMP/aligned.apk"
# Generate only on demand for this separate package. Never print or commit private sign data.
if [[ ! -f "$KEYSTORE" ]]; then
  umask 077
  keytool -genkeypair -keystore "$KEYSTORE" -storetype PKCS12 -storepass:env BENCH_KS_PASS -keypass:env BENCH_KS_PASS -alias launcher-preview -keyalg RSA -keysize 2048 -validity 3650 -dname "CN=OpenCore Launcher Preview Test" >/dev/null
fi
"$B/apksigner" sign --ks "$KEYSTORE" --ks-key-alias launcher-preview --ks-pass env:BENCH_KS_PASS --key-pass env:BENCH_KS_PASS --min-sdk-version 29 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$TMP/signed.apk" "$TMP/aligned.apk"
"$B/apksigner" verify --verbose --print-certs "$TMP/signed.apk" > "$OUT/signing.txt"
"$B/zipalign" -c -P 16 4 "$TMP/signed.apk"
"$B/aapt2" dump badging "$TMP/signed.apk" > "$OUT/badging.txt"
"$B/aapt2" dump permissions "$TMP/signed.apk" > "$OUT/permissions.txt"
"$NDK/bin/llvm-readelf" -h -l -d --dyn-syms "$NATIVE_SO" > "$OUT/elf.txt"
mv "$TMP/signed.apk" "$OUT/OpenCoreLauncherPreview-0.1.0-arm64.apk"
sha256sum "$OUT/OpenCoreLauncherPreview-0.1.0-arm64.apk"
