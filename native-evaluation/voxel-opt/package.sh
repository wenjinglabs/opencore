#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
: "${TOOLS:?verified SDK and NDK root}"
: "${NATIVE_SO:?linked ARM64 Rust GLES3 shared library}"
: "${KEYSTORE:?private disposable test key}"
: "${BENCH_KS_PASS:?signing password in environment}"
TOOLS="$(realpath "$TOOLS")"; NATIVE_SO="$(realpath "$NATIVE_SO")"
OUT="${OUT:-$ROOT/build}";mkdir -p "$OUT";OUT="$(realpath "$OUT")"
B="$TOOLS/sdk/build-tools";JAR="$TOOLS/sdk/android.jar"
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
"$B/apksigner" verify --verbose --print-certs "$TMP/signed.apk" > "$OUT/signing.txt"
"$B/zipalign" -c -P 16 4 "$TMP/signed.apk"
"$B/aapt2" dump permissions "$TMP/signed.apk" > "$OUT/permissions.txt"
"$B/aapt2" dump badging "$TMP/signed.apk" > "$OUT/badging.txt"
"$NDK/bin/llvm-readelf" -h -l -d --dyn-syms "$NATIVE_SO" > "$OUT/elf.txt"
mv "$TMP/signed.apk" "$OUT/OpenCoreVoxelPreview-0.2.0-arm64.apk"
sha256sum "$OUT/OpenCoreVoxelPreview-0.2.0-arm64.apk"
