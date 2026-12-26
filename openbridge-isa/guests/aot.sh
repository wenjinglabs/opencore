#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Compile a separate runner with static, position-independent native kernels.
set -euo pipefail
cd "$(dirname "$0")/.."
case "$(rustc -vV | awk '/^host:/ {print $2}')" in
    aarch64-apple-darwin|aarch64-*-linux-*) arch=arm64 ;;
    x86_64-apple-darwin|x86_64-*-linux-*) arch=x64 ;;
    *) echo "AOT requires an ARM64 or x86-64 host" >&2; exit 2 ;;
esac
if (( $# == 0 )); then
    set -- build/guests/{x64,arm64}/{wc,sum,upper,lower,tr}
    if [[ -f build/sbase/x64/cksum && -f build/sbase/arm64/cksum ]]; then
        set -- "$@" build/sbase/{x64,arm64}/cksum
    fi
fi
export CARGO_TARGET_DIR="$PWD/build/aot"
cargo build --offline --locked --release --bin openbridge-isa
compiler="$CARGO_TARGET_DIR/release/openbridge-isa"
tmp="$(mktemp -d "$CARGO_TARGET_DIR/stage.XXXXXXXX")"
trap 'rm -rf "$tmp"' EXIT
export OPENBRIDGE_AOT_SOURCE="$tmp/kernels.rs"
"$compiler" aot "$arch" "$@" > "$OPENBRIDGE_AOT_SOURCE"
cargo rustc --offline --locked --release --bin openbridge-isa -- --cfg openbridge_aot
cp "$compiler" "$tmp/openbridge-isa"
mv "$tmp/openbridge-isa" "$CARGO_TARGET_DIR/openbridge-isa"
echo "Built build/aot/openbridge-isa"
