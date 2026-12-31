#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 2 ]]; then echo 'usage: build.sh host|android OUTDIR' >&2; exit 2; fi
root="$(cd "$(dirname "$0")" && pwd)"; mkdir -p "$2"; out="$(realpath "$2")"
(cd "$root"; sha256sum -c benchmark-inputs.sha256)
rustc="${RUSTC:-rustc}"
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1 -Cdebuginfo=0)
case "$1" in
 host)
  "$rustc" "${flags[@]}" "$root/paired.rs" -o "$out/paired"
  "$rustc" "${flags[@]}" "$root/profile.rs" -o "$out/profile"
  "$rustc" "${flags[@]}" "$root/profile_candidate_main.rs" -o "$out/profile-candidate"
  "$rustc" "${flags[@]}" --test "$root/paired.rs" -o "$out/core-tests"
  ;;
 android)
  : "${NDK:?set verified NDK}"
  llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
  "$rustc" "${flags[@]}" --target aarch64-linux-android -C "linker=$llvm/aarch64-linux-android29-clang" \
    -Clink-arg=-Wl,-z,max-page-size=16384 -Clink-arg=-Wl,-z,common-page-size=16384 -Crelocation-model=pic -Cstrip=debuginfo \
    "$root/paired.rs" -o "$out/paired-arm64"
  "$llvm/llvm-readelf" -h -l -d "$out/paired-arm64" > "$out/android-elf.txt"
  ;;
 *)exit 2;;
esac
