#!/bin/sh
set -eu
cd "$(dirname "$0")"
export RING_RS=${RING_RS:-$(realpath ../dev1/adaptive.rs)}
export BATCH_RS=${BATCH_RS:-$(realpath ../dev2/batch.rs)}
export BOUNDED_RS=$(realpath ../../../phone-bench/native/src/bounded_b.inc.rs)
RUSTC=${RUSTC:-rustc}
"$RUSTC" --edition=2024 -A dead_code -C overflow-checks=y -O oracle.rs -o oracle
./oracle > oracle.txt
"$RUSTC" --edition=2024 -A dead_code -O count.rs -o count
{ echo 'input,B,ring,batch'; ./count; } > counts.csv
cat oracle.txt counts.csv
