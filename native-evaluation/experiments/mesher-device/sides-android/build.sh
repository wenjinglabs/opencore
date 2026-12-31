#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 3 ]]; then
  echo 'usage: RUSTC=/verified/rustc NDK=/verified/android-ndk-r27c build.sh REPO_ROOT PINNED_SIDES_RS BUILD_DIR' >&2; exit 2
fi
repo="$(realpath "$1")"; pinned="$(realpath "$2")"; out="$3"
mkdir -p "$out"; out="$(realpath "$out")"
: "${RUSTC:?Set verified Rust 1.97.0 compiler path}"
: "${NDK:?Set verified official NDK r27c path}"
sides="$repo/native-evaluation/experiments/mesher-followup/sides"
padding="$repo/native-evaluation/experiments/mesher-followup/padding"
"$RUSTC" -V | grep -Eq '^rustc 1\.97\.0 \(2d8144b78 '
grep -Eq '^Pkg.Revision[[:space:]]*=[[:space:]]*27\.2\.12479018[[:space:]]*$' "$NDK/source.properties"
cc="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android29-clang"
[[ -x "$cc" ]]
python3 "$sides/prepare.py" "$pinned" "$sides/inline.patch" "$sides/bitset.patch" "$out/harness.rs"
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=abort -Cdebuginfo=0 -Coverflow-checks=no)
"$RUSTC" "${flags[@]}" --target aarch64-linux-android -C "linker=$cc" -Clink-arg=-Wl,-z,max-page-size=16384 -Clink-arg=-Wl,-z,common-page-size=16384 -Crelocation-model=pic -Cstrip=debuginfo "$out/harness.rs" -o "$out/sides-bench-android-arm64"
python3 "$padding/check_elf.py" "$out/sides-bench-android-arm64"
"$RUSTC" "${flags[@]}" -Ctarget-cpu=generic "$out/harness.rs" -o "$out/sides-host"
"$out/sides-host" oracle
gzip -n -9 -c "$out/sides-bench-android-arm64" > "$out/sides-bench-android-arm64.gz"
sha256sum "$out/sides-bench-android-arm64" "$out/sides-bench-android-arm64.gz" "$out/harness.rs"
