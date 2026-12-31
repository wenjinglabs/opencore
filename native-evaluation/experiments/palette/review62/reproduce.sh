#!/bin/sh
# Run in an extracted project with the review62/ and dev62/ directory layout.
# Uses only the two upstream files and two separate candidate files, no dependencies.
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
cp ../dev62/upstream/crates/horizon-core/src/storage.rs "$tmp/storage.rs"
cp ../dev62/upstream/crates/horizon-core/src/paletted.rs "$tmp/old_inspect.rs"
cp ../dev62/dense-candidate/paletted.rs "$tmp/new_inspect.rs"
for file in "$tmp/old_inspect.rs" "$tmp/new_inspect.rs"; do
    printf '\npub fn review_ids(a:&[u32])->(Vec<u32>,Vec<u32>) { palette_ids(a) }\n' >> "$file"
done
sed 's#../dev62/upstream/crates/horizon-core/src/storage.rs#storage.rs#' dense_parity.rs > "$tmp/dense_parity.rs"
rustc --edition=2024 -O -C overflow-checks=yes "$tmp/dense_parity.rs" -o "$tmp/dense_parity"
"$tmp/dense_parity"
rustc --edition=2024 -O -C overflow-checks=yes parity.rs -o "$tmp/parity"
"$tmp/parity"
