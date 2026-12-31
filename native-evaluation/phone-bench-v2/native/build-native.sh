#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 2 ]]; then echo 'usage: build-native.sh host|android OUTDIR' >&2; exit 2; fi
here=$(cd -- "$(dirname -- "$0")" && pwd)
mkdir -p -- "$2"; out=$(cd -- "$2" && pwd)
rustc=${RUSTC:-rustc}
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cdebuginfo=0 -Coverflow-checks=no)
case "$1" in
    host)
        "$rustc" "${flags[@]}" --test "$here/src/lib.rs" -o "$out/native-tests"
        "$out/native-tests"
        "$rustc" "${flags[@]}" -Cpanic=abort --crate-name phonebench --crate-type rlib "$here/src/lib.rs" -o "$out/libphonebench.rlib"
        "$rustc" "${flags[@]}" -Cpanic=abort "$here/src/main.rs" --extern "phonebench=$out/libphonebench.rlib" -o "$out/phone-bench-host"
        ;;
    android)
        "$rustc" "${flags[@]}" -Cpanic=abort --crate-name phonebench --crate-type staticlib --target aarch64-linux-android "$here/src/lib.rs" -o "$out/libphonebench.a"
        ;;
    *) exit 2;;
esac
