#!/usr/bin/env bash
# Assemble an asset-free Android benchmark APK from already-built Rust staticlib.
# Toolchain must be provisioned explicitly; no downloads here.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
: "${TOOLS:?set TOOLS to verified tools directory}"
: "${RUST_STATICLIB:?set RUST_STATICLIB to built ARM64 Rust archive}"
: "${KEYSTORE:?set KEYSTORE to disposable private test signing store}"
: "${BENCH_KS_PASS:?set BENCH_KS_PASS in env, never paste in source}"
: "${LICENSE_FILE:?set LICENSE_FILE to checked upstream MIT notice}"
: "${NOTICE_FILE:?set NOTICE_FILE to checked third-party notice}"
OUT="${OUT:-$ROOT/build}"
TOOLS="$(realpath "$TOOLS")"
RUST_STATICLIB="$(realpath "$RUST_STATICLIB")"
LICENSE_FILE="$(realpath "$LICENSE_FILE")"
NOTICE_FILE="$(realpath "$NOTICE_FILE")"
B="$TOOLS/sdk/build-tools"
JAR="$TOOLS/sdk/android.jar"
NDK="$TOOLS/sdk/ndk/toolchains/llvm/prebuilt/linux-x86_64"
CC="$NDK/bin/aarch64-linux-android26-clang"
STRIP="$NDK/bin/llvm-strip"
JAVAC="$TOOLS/javac"
for f in "$CC" "$STRIP" "$JAVAC" "$B/aapt2" "$B/d8" "$B/zipalign" "$B/apksigner"; do test -x "$f" || { echo "Missing executable $f" >&2; exit 1; }; done
for f in "$RUST_STATICLIB" "$JAR" "$LICENSE_FILE" "$NOTICE_FILE"; do test -r "$f" || { echo "Missing file $f" >&2; exit 1; }; done
mkdir -p "$OUT"
OUT="$(realpath "$OUT")"
TMP="$(mktemp -d "$OUT/package.XXXXXXXX")"
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$TMP/classes" "$TMP/dex" "$TMP/lib/arm64-v8a"
mapfile -d '' SRC < <(find "$ROOT/android/src" -type f -name '*.java' -print0)
test "${#SRC[@]}" -gt 0
"$JAVAC" -source 8 -target 8 -classpath "$JAR" -encoding UTF-8 -d "$TMP/classes" "${SRC[@]}"
mapfile -d '' CLASS < <(find "$TMP/classes" -type f -name '*.class' -print0)
"$B/d8" --release --min-api 26 --lib "$JAR" --output "$TMP/dex" "${CLASS[@]}"
test -f "$TMP/dex/classes.dex"
"$CC" -fPIC -O2 -shared -Wl,--no-undefined -Wl,--version-script="$ROOT/android/jni/exports.map" -Wl,--gc-sections -Wl,-z,max-page-size=16384 -Wl,--build-id=sha1 \
  "$ROOT/android/jni/bench_jni.c" "$RUST_STATICLIB" -ldl -llog -lm -o "$TMP/lib/arm64-v8a/libopencorebench.so"
"$STRIP" --strip-unneeded "$TMP/lib/arm64-v8a/libopencorebench.so"
"$B/aapt2" link -I "$JAR" --manifest "$ROOT/android/AndroidManifest.xml" -o "$TMP/base.apk"
python3 - "$TMP" "$LICENSE_FILE" "$NOTICE_FILE" "$ROOT/native" "$TOOLS" <<'PY'
import pathlib, sys, zipfile
from hashlib import sha256
p=pathlib.Path(sys.argv[1])
license=pathlib.Path(sys.argv[2]).read_bytes()
notices=pathlib.Path(sys.argv[3]).read_bytes()
if sha256(license).hexdigest()!="b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df":
    raise RuntimeError("Wrong source MIT notice")
if sha256(notices).hexdigest()!="7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a":
    raise RuntimeError("Wrong source third-party notice")
with zipfile.ZipFile(p/"base.apk", "a") as a:
    a.write(p/"dex/classes.dex", "classes.dex", compress_type=zipfile.ZIP_DEFLATED)
    a.write(p/"lib/arm64-v8a/libopencorebench.so", "lib/arm64-v8a/libopencorebench.so", compress_type=zipfile.ZIP_STORED)
    a.writestr("assets/license/upstream-MIT.txt",license,compress_type=zipfile.ZIP_DEFLATED)
    a.writestr("assets/license/THIRD_PARTY_NOTICES.md",notices,compress_type=zipfile.ZIP_DEFLATED)
    native=pathlib.Path(sys.argv[4])
    tools=pathlib.Path(sys.argv[5])
    for file in ["LICENSE-OpenCore-Apache-2.0","PROVENANCE.md"]:
        a.write(native/file, "assets/license/"+file, compress_type=zipfile.ZIP_DEFLATED)
    a.write(tools/"rust/share/doc/rust/COPYRIGHT-library.html", "assets/license/Rust-COPYRIGHT-library.html", compress_type=zipfile.ZIP_DEFLATED)
    rust_std=tools/"unpacked/rust-std-1.97.0-aarch64-linux-android"
    for file in ["LICENSE-MIT","LICENSE-APACHE"]:
        a.write(rust_std/file, "assets/license/Rust-"+file, compress_type=zipfile.ZIP_DEFLATED)
PY
"$B/zipalign" -P 16 -f 4 "$TMP/base.apk" "$TMP/aligned.apk"
# Never print or commit the private signing store/pass. A test key is not a release key.
if [ ! -f "$KEYSTORE" ]; then
  keytool -genkeypair -keystore "$KEYSTORE" -storetype PKCS12 -storepass:env BENCH_KS_PASS -keypass:env BENCH_KS_PASS \
    -alias opencore-bench -keyalg RSA -keysize 2048 -validity 3650 -dname "CN=OpenCore Adaptive Bench Test" >/dev/null
fi
"$B/apksigner" sign --ks "$KEYSTORE" --ks-key-alias opencore-bench --ks-pass env:BENCH_KS_PASS --key-pass env:BENCH_KS_PASS \
  --min-sdk-version 26 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$TMP/signed.apk" "$TMP/aligned.apk"
"$B/apksigner" verify --verbose --print-certs "$TMP/signed.apk"
"$B/zipalign" -c -P 16 4 "$TMP/signed.apk"
"$B/aapt2" dump badging "$TMP/signed.apk" > "$OUT/badging.txt"
"$B/aapt2" dump permissions "$TMP/signed.apk" > "$OUT/permissions.txt"
"$NDK/bin/llvm-readelf" -h -l -d --dyn-syms "$TMP/lib/arm64-v8a/libopencorebench.so" > "$OUT/elf.txt"
mv "$TMP/signed.apk" "$OUT/OpenCoreAdaptiveBench-0.2.0-arm64.apk"
sha256sum "$OUT/OpenCoreAdaptiveBench-0.2.0-arm64.apk"
