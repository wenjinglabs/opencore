#!/usr/bin/env bash
# Regenerate the checked-in extracted fixture inputs from locally supplied exact pinned text.
set -euo pipefail
h="$(cd "$(dirname "$0")" && pwd)"
if [[ $# != 1 ]]; then echo 'usage: refresh.sh DIR_CONTAINING_PINNED_UPSTREAM_FILES' >&2; exit 2; fi
inputs="$(realpath "$1")"; work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
python3 "$h/padding-source/prepare.py" --source-dir "$inputs" --out-dir "$work/padding"
python3 "$h/sides-source/prepare.py" "$inputs/sides.rs" "$h/sides-source/inline.patch" "$h/sides-source/bitset.patch" "$work/sides.rs"
mkdir -p "$h/pinned/padding"
for f in before.rs after.rs chunk.rs paletted.rs storage.rs probe.rs; do cp "$work/padding/$f" "$h/pinned/padding/$f"; done
cp "$work/sides.rs" "$h/pinned/sides.rs"
(cd "$h"; sha256sum -c source-inputs.sha256)
python3 "$h/adapt.py"
