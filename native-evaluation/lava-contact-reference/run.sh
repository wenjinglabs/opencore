#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; out="$(mktemp -d)";trap 'rm -rf "$out"' EXIT
"${RUSTC:-rustc}" --edition=2024 -C opt-level=3 "$here/verify.rs" -o "$out/verify"
"$out/verify"
