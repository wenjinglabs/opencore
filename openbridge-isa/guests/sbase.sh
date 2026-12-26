#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Cross-build unmodified sbase sources. The caller can supply the release
# archive for a fully offline build. No third-party sources enter Cargo.
set -euo pipefail
if (( $# > 1 )); then echo "usage: bash guests/sbase.sh [sbase-0.1.tar.gz]" >&2; exit 2; fi
archive="${1:-}"
if [[ -n "$archive" && "$archive" != /* ]]; then archive="$PWD/$archive"; fi
cd "$(dirname "$0")/.."
mkdir -p build/sbase
out="$PWD/build/sbase"
tmp=$(mktemp -d "$out/stage.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
if [[ -z "$archive" ]]; then
    curl -fsSL --proto '=https' https://dl.suckless.org/sbase/sbase-0.1.tar.gz -o "$tmp/release.tar.gz"
else
    cp "$archive" "$tmp/release.tar.gz"
fi
python3 - "$tmp/release.tar.gz" <<'PY'
from hashlib import sha256
from pathlib import Path
import sys

expected = "86f6bb67bcc7df3ba7a3f11da72eaeb2cf58c23e9a35a7dbcd316395d934c634"
if sha256(Path(sys.argv[1]).read_bytes()).hexdigest() != expected:
    raise SystemExit("Unexpected sbase archive, expected sbase-0.1.tar.gz")
PY
export SBASE_ZIG="$(command -v "${ZIG:-zig}")"
if [[ "$("$SBASE_ZIG" version)" != 0.14.1 ]]; then
    echo "Expected Zig 0.14.1 for reproducible guest instructions" >&2
    exit 2
fi
# Avoid expanding paths with spaces inside make recipes.
printf '%s\n' '#!/bin/sh' 'exec "$SBASE_ZIG" "$@"' > "$tmp/zig"
chmod +x "$tmp/zig"
export PATH="$tmp:$PATH"
tools=(true false basename dirname echo cat wc rev head uniq expand cut tr fold cksum sort printf
       grep sed nl tail paste test strings unexpand tee od expr)
for arch in x64 arm64; do
    if [[ "$arch" == x64 ]]; then cpu=x86_64; else cpu=aarch64; fi
    mkdir -p "$tmp/$arch" "$out/$arch"
    tar -xzf "$tmp/release.tar.gz" -C "$tmp/$arch" --strip-components 1
    make -C "$tmp/$arch" -j4 CC="zig cc -target $cpu-linux-musl -mcpu=baseline" \
        CFLAGS="-Oz -g0 -fno-pie -fno-vectorize -fno-slp-vectorize -fno-stack-protector" \
        LDFLAGS="-static -no-pie -s" AR="zig ar" RANLIB="zig ranlib" "${tools[@]}"
    for tool in "${tools[@]}"; do cp "$tmp/$arch/$tool" "$out/$arch/$tool"; done
    echo "Built ${#tools[@]} static Linux $arch tools in build/sbase/$arch"
done
cp "$tmp/x64/LICENSE" "$out/LICENSE"
cp "$tmp/release.tar.gz" "$out/sbase-0.1.tar.gz"
