#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Awarnings "$here/cache-bench.rs" -o "$out/cache-bench"
if [[ -n "${CPU:-}" ]];then taskset -c "$CPU" "$out/cache-bench";else "$out/cache-bench";fi
