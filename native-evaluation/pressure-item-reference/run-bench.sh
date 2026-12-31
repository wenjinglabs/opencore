#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)";p="$(dirname "$here")";out="$(mktemp -d)";trap 'rm -rf "$out"' EXIT
cd "$p";sha256sum -c "$here/pins.sha256" >&2
mkdir "$out/indexed-heap"
cp "$p/scheduled-ticks/queue.rs" "$here/plate.rs" "$out/"
if [[ "${1:-}" == wheel ]];then cp "$here/bench-wheel.rs" "$out/bench.rs";else cp "$here/bench.rs" "$out/bench.rs";fi
cp "$p/scheduled-ticks/indexed-heap/heap.rs" "$out/indexed-heap/"
"${RUSTC:?verified compiler}" --edition=2024 -C opt-level=3 -Awarnings "$out/bench.rs" -o "$out/bench"
if [[ -n "${CPU:-}" ]];then taskset -c "$CPU" "$out/bench";else "$out/bench";fi
