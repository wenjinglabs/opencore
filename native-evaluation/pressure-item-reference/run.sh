#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)";p="$(dirname "$here")";out="$(mktemp -d)";trap 'rm -rf "$out"' EXIT
cd "$p";sha256sum -c "$here/pins.sha256"
mkdir "$out/indexed-heap"
cp "$p/scheduled-ticks/queue.rs" "$here/plate.rs" "$here/verify.rs" "$out/"
cp "$p/scheduled-ticks/indexed-heap/heap.rs" "$out/indexed-heap/"
"${RUSTC:?verified compiler}" --edition=2024 -C opt-level=3 -Awarnings "$out/verify.rs" -o "$out/verify"
"$out/verify"
