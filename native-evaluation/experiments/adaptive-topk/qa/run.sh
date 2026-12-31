#!/bin/sh
set -eu
cd "$(dirname "$0")"; Q=$(pwd); SOURCES=$(realpath ../../../phone-bench/native/src); ROOT=$Q
[ $# -eq 2 ]
tag=$2
RUSTC=${RUSTC:-rustc}
[ -x "$RUSTC" ] || RUSTC=$(command -v rustc)
BASE="$SOURCES/bounded_a.inc.rs" V1="$SOURCES/bounded_b.inc.rs" VARIANT="$(realpath "$1")" ADAPTER="$Q/$tag.inc" "$RUSTC" --edition=2024 -C opt-level=2 -C overflow-checks=yes "$Q/selector_qa.rs" -o "$Q/oracle-$tag"
"$Q/oracle-$tag"
