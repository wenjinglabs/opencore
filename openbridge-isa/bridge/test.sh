#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail
: "${JAVA_HOME:?Set JAVA_HOME to a JDK with --release 8 support}"
cd "$(dirname "$0")/.."
api=../openbridge-api/src/main/java/io/opencore/openbridge
out="$(mktemp -d "${TMPDIR:-/tmp}/openbridge-isa.XXXXXXXX")"
trap 'rm -rf "$out"' EXIT
mkdir -p "$out"/{host,module}
"$JAVA_HOME/bin/javac" --release 8 -Xlint:-options -d "$out/host" "$api"/*.java bridge/test/Smoke.java
"$JAVA_HOME/bin/javac" --release 8 -Xlint:-options -h "$out" -cp "$out/host" -d "$out/module" \
    bridge/src/io/opencore/openbridge/isa/*.java
"$JAVA_HOME/bin/jar" cf "$out/module.jar" -C "$out/module" .

cargo build --locked --offline --release --lib
case "$(uname -s)" in
    Darwin) platform=darwin; ext=dylib; link=(-dynamiclib -Wl,-dead_strip -framework Security -framework CoreFoundation -liconv) ;;
    Linux) platform=linux; ext=so; link=(-shared -Wl,--gc-sections -lpthread -ldl -lm) ;;
    *) echo "Run the JNI smoke test on macOS or Linux" >&2; exit 1 ;;
esac
"${CC:-cc}" -O2 -fPIC -Wall -Wextra -Werror -Iinclude -I"$out" \
    -I"$JAVA_HOME/include" -I"$JAVA_HOME/include/$platform" bridge/jni.c \
    "${CARGO_TARGET_DIR:-build/cargo}/release/libopenbridge_isa.a" "${link[@]}" \
    -o "$out/libopenbridge_isa_jni.$ext"
"$JAVA_HOME/bin/java" -Xcheck:jni -Djava.library.path="$out" -cp "$out/host" Smoke "$out/module.jar"
