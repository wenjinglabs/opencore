#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified Rust 1.97}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
tmp="$(mktemp -d "$out/source.XXXXXXXX")";g="$tmp/generated"
python3 "$h/prepare.py" "$g"
# Verify exact underlying generated core before adding test-only independent
# module. The normal production-shaped source is never changed.
(cd "$g" && sha256sum -c "$h/results/generated.sha256")
cat "$h/independent.rs" >>"$g/main.rs"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg service_fault --test "$g/main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/independent-tests"
"$out/independent-tests" independent_swd2:: --test-threads=1 --nocapture
