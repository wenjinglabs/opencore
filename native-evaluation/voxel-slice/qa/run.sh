#!/bin/sh
set -eu
cd "$(dirname "$0")"
RUSTC=${RUSTC:-../../voxel-tools/rust/bin/rustc}
for name in world_oracle game_oracle; do
 "$RUSTC" --edition=2024 -C opt-level=2 -C overflow-checks=yes --test "$name.rs" -o "$name-test"
 timeout 35 "./$name-test" --test-threads=1
done
