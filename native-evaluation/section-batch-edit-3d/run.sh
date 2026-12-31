#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)";p="$(dirname "$here")";out="$(mktemp -d)";trap 'rm -rf "$out"' EXIT
cd "$p";sha256sum -c "$here/pins.sha256"
python3 "$p/section-payload-owner-3d/prepare.py" "$out/generated"
cat "$here/extension.rs" >> "$out/generated/owner.rs"
cp "$here/verify.rs" "$here/door_pair.rs" "$out/generated/"
"${RUSTC:?verified Rust compiler}" --edition=2024 -C opt-level=3 -Awarnings "$out/generated/verify.rs" -o "$out/verify"
"$out/verify"

"${RUSTC:?verified Rust compiler}" --edition=2024 --test -C opt-level=2 -Awarnings "$out/generated/verify.rs" -o "$out/tests"
"$out/tests" batch_overflow_tests --nocapture
