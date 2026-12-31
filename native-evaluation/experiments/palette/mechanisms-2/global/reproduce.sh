#!/bin/sh
# Inputs are NOT downloaded by this script. Run from a prepared source-only dir.
# baseline, storage and prefix derive from the exact MIT pin named in NOTES.md.
set -eu
RUSTC=${RUSTC:-rustc}
CPU=${CPU:-0}
RUN=${RUN:-./results}
mkdir -p "$RUN"
echo '23c7eebd1796b7255ba56d895341b9de62314f4fe6bb9838e42091a24597fbfc  paletted.rs.orig' | sha256sum -c -
echo '09f4ea9622d422285f430dc45ab81213cf2f8c3655df7d7f5d324095c0353b28  storage.rs.orig' | sha256sum -c -
echo '94ca088f19d94004d72e5ce72841393d092dd5a58ebfecc0d92cd1da6d478a7c  global.patch' | sha256sum -c -
patch --batch --fuzz=0 -o "$RUN/paletted.checked.rs" paletted.rs.orig global.patch
cmp "$RUN/paletted.checked.rs" paletted.rs
python3 check_scope.py
echo 'c210feed7461f2a05e3bc1db62df4fea947584e0518b7549883ceca1785fbad1  paletted.rs' | sha256sum -c -
"$RUSTC" -Vv
"$RUSTC" --edition 2024 -Copt-level=3 -Ccodegen-units=1 bench.rs -o "$RUN/timing"
"$RUSTC" --edition 2024 -Copt-level=3 -Ccodegen-units=1 --cfg count_alloc bench.rs -o "$RUN/alloc"
"$RUN/alloc" > "$RUN/alloc.csv"
taskset -c "$CPU" "$RUN/timing" > "$RUN/time.csv"
python3 summarize.py "$RUN/time.csv" > "$RUN/summary.csv"
"$RUSTC" --edition 2024 -Copt-level=3 -Ccodegen-units=1 repeat.rs -o "$RUN/repeat"
taskset -c "$CPU" "$RUN/repeat" > "$RUN/repeat.csv"
python3 summarize.py "$RUN/repeat.csv" > "$RUN/repeat-summary.csv"
# Optional incremental control: use the previously reviewed prefix-only candidate.
if test -f prefix.rs; then
  "$RUSTC" --edition 2024 -Copt-level=3 -Ccodegen-units=1 --cfg base_prefix repeat.rs -o "$RUN/prefix"
  taskset -c "$CPU" "$RUN/prefix" > "$RUN/prefix.csv"
  python3 summarize.py "$RUN/prefix.csv" > "$RUN/prefix-summary.csv"
fi
# Save-only guardrail: deliberately separate from constructor results.
if test -f direct_ops.rs; then
  "$RUSTC" --edition 2024 -Copt-level=3 -Ccodegen-units=1 direct_ops.rs -o "$RUN/save"
  for s in direct direct2; do
    taskset -c "$CPU" "$RUN/save" > "$RUN/$s.csv"
    python3 summarize.py "$RUN/$s.csv" > "$RUN/$s-summary.csv"
  done
fi
