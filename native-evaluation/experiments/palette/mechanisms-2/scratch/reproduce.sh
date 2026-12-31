#!/bin/sh
# Set DEV62 to an already-prepared dev62/ with sha-pinned MIT upstream and previous dense candidate.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
: "${DEV62:?Set DEV62 to the prepared dev62/ directory}"
: "${RUSTC:=rustc}"
: "${PIN:=}"
DEV62=$(CDPATH= cd -- "$DEV62" && pwd)
work=$(mktemp -d)
# Logs persist in this directory; no tracked upstream/candidate edits.
echo "Artifacts: $work"
cd "$work"
old="$DEV62/upstream/crates/horizon-core/src"
printf '%s  %s\n' 23c7eebd1796b7255ba56d895341b9de62314f4fe6bb9838e42091a24597fbfc "$old/paletted.rs" 09f4ea9622d422285f430dc45ab81213cf2f8c3655df7d7f5d324095c0353b28 "$old/storage.rs" | sha256sum -c -
for t in base prior candidate; do
    mkdir "$t"; cp "$old/paletted.rs" "$old/storage.rs" "$t/"
    cp "$DEV62/upstream/LICENSE" "$DEV62/upstream/THIRD_PARTY_NOTICES.md" "$t/"
    printf 'pub mod paletted; pub mod storage;\n' >"$t/lib.rs"
done
cp "$DEV62/dense-candidate/paletted.rs" prior/
(cd candidate && patch --fuzz=0 -p1 <"$here/scratch-v3.patch")
printf '%s  %s\n' edc0e84cc181db218f08b8c0d782c0ec107f25c41fca284f57f0490ab24ecb19 candidate/paletted.rs | sha256sum -c -
for t in base prior candidate; do
   "$RUSTC" --edition=2024 -Copt-level=3 --crate-name "$t" --crate-type rlib "$t/lib.rs" -o "lib$t.rlib"
done
ext='--extern base=libbase.rlib --extern prior=libprior.rlib --extern candidate=libcandidate.rlib'
cp "$here/bench.rs" "$here/alloc.rs" "$here/cpu_clock.rs" "$here/cold.rs" .
"$RUSTC" --edition=2024 -Copt-level=3 $ext bench.rs -o bench
"$RUSTC" --edition=2024 -Copt-level=3 $ext --cfg 'feature="alloc"' bench.rs -o count
runner() {
    if [ -n "$PIN" ]; then taskset -c "$PIN" "$@"; else "$@"; fi
}
runner ./count >warm-alloc.csv
runner ./bench "${REPS:-256}" "${TRIPLES:-18}" >cpu.csv
python3 "$here/summary.py" cpu.csv >summary.csv
for t in base prior candidate; do
   "$RUSTC" --edition=2024 -Copt-level=3 --extern "qa=lib$t.rlib" cold.rs -o "cold-$t"
   for k in high32 broad32 high512 hash lowbit_collide64 broad513 broad4096; do "./cold-$t" "$k"; done >"cold-$t.csv"
done
cat summary.csv
