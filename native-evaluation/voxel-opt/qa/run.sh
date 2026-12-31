#!/bin/sh
set -eu
cd "$(dirname "$0")"
RUSTC=${RUSTC:-../../voxel-tools/rust/bin/rustc}
"$RUSTC" --edition=2024 -C opt-level=3 -C overflow-checks=yes --test mesh_oracle.rs -o mesh-oracle
timeout 45 ./mesh-oracle --test-threads=1 --nocapture
