#!/usr/bin/env bash
# Only local, already hash-verified four text files and our three patches.
set -eu
cd "$(dirname "$0")"
u=../dev62/upstream
mkdir -p inputs
for name in LICENSE THIRD_PARTY_NOTICES.md; do cp "$u/$name" "inputs/$name"; done
for name in paletted.rs storage.rs; do cp "$u/crates/horizon-core/src/$name" "inputs/$name"; done
cp ../dev62/candidate/uniform.patch inputs/
cp ../dev62/dense-candidate/dense.patch inputs/
cp ../dev62/prefix-candidate/prefix.patch inputs/
sha256sum -c SHA256SUMS
