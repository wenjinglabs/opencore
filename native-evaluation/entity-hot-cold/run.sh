#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)";p="$(dirname "$here")";out="$(mktemp -d)";trap 'rm -rf "$out"' EXIT
cd "$p";sha256sum -c "$here/pins.sha256" >&2
cat "$p/entity-layout/layout.rs" "$here/extension.rs" > "$out/entity.rs";cp "$here/probe.rs" "$out/"
"${RUSTC:?verified compiler}" --edition=2024 -C opt-level=3 -C codegen-units=1 "$out/probe.rs" -o "$out/probe"
if [[ -n "${CPU:-}" ]];then taskset -c "$CPU" "$out/probe";else "$out/probe";fi
