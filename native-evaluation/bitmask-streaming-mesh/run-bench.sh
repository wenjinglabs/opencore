#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}"
mode="${MODE:-adaptive}";case "$mode" in adaptive)src=bench.rs;; mask-only)src=bench-mask-only.rs;; *) exit 2;;esac
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Awarnings "$here/$src" -o "$out/bench"
if [[ -n "${CPU:-}" ]]; then taskset -c "$CPU" "$out/bench";else "$out/bench";fi
