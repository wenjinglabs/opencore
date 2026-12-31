#!/usr/bin/env bash
# Offline entry point: rustc 1.97+; needs GNU patch and SHA-256 checker.
set -eu
cd "$(dirname "$0")"
sha256sum -c SHA256SUMS
export LC_ALL=C
RUSTC=${RUSTC:-rustc}
O=$(mktemp -d)
printf 'Results: %s\n' "$O"
for v in base ${VARIANTS:-uniform dense prefix}; do
 mkdir -p "$O/$v"
 cp inputs/{paletted,storage}.rs tests/qa-lib.rs tests/oracle.rs "$O/$v/"
 if [[ "$v" != base ]]; then patch -s "$O/$v/paletted.rs" "inputs/$v.patch"; fi
 "$RUSTC" --edition=2024 -C opt-level=3 --crate-name "$v" --crate-type rlib "$O/$v/qa-lib.rs" -o "$O/$v/lib$v.rlib"
 # Private helper's u16 boundary: only the test target receives appended code.
 cat "$O/$v/paletted.rs" tests/qa-private.rs > "$O/$v/paletted-test-only.rs"
 sed s/paletted.rs/paletted-test-only.rs/ "$O/$v/qa-lib.rs" > "$O/$v/qa-testlib.rs"
 "$RUSTC" --edition=2024 --test -C opt-level=2 "$O/$v/qa-testlib.rs" -o "$O/$v/unit"
 "$O/$v/unit" --test-threads=1
 "$O/$v/unit" --ignored --exact paletted::tests::index_check_matches_an_entry_by_entry_scan
 if [[ "$v" != base ]]; then
   "$RUSTC" --edition=2024 -C opt-level=2 --extern "base=$O/base/libbase.rlib" --extern "trial=$O/$v/lib$v.rlib" tests/extended-diff.rs -o "$O/$v/diff"
   "$O/$v/diff"
 fi
 for probe in metrics workers; do
   "$RUSTC" --edition=2024 -C opt-level=3 --extern "qa=$O/$v/lib$v.rlib" "tests/qa-$probe.rs" -o "$O/$v/$probe"
 done
 for scenario in uniform layered4 states32 states32-high states32-sparse states32-wide states300; do "$O/$v/metrics" "$scenario"; done
 for scenario in control low high sparse wide; do "$O/$v/workers" 4 "$scenario"; done
 if [[ "$v" = dense ]]; then
  "$RUSTC" --edition=2024 -C opt-level=3 --extern "qa=$O/$v/lib$v.rlib" tests/after-spread.rs -o "$O/$v/after-spread"
  "$O/$v/after-spread"
 fi
 if [[ "${ANDROID_RLIB:-0}" = 1 ]]; then
  "$RUSTC" --edition=2024 --target aarch64-linux-android --crate-name "$v" --crate-type rlib -C opt-level=3 "$O/$v/qa-lib.rs" -o "$O/$v/libandroid.rlib"
  obj=$(ar t "$O/$v/libandroid.rlib" | grep rcgu.o | head -1)
  ar p "$O/$v/libandroid.rlib" "$obj" > "$O/$v/android.o"; readelf -h "$O/$v/android.o" | grep Machine
 fi
done
