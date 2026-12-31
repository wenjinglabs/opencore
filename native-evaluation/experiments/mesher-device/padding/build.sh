#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 3 || ! "$1" =~ ^(host|android|android-object)$ ]]; then
    echo 'usage: RUSTC=/path/to/rustc NDK=/path/to/android-ndk-r27c build.sh host|android|android-object SOURCE_DIR BUILD_DIR' >&2
    exit 2
fi
here=$(cd "$(dirname "$0")" && pwd)
mode=$1; src=$2; out=$3
rustc=${RUSTC:-rustc}
"$rustc" -V | grep -q '^rustc 1\.97\.0 '
python3 "$here/prepare.py" --source-dir "$src" --out-dir "$out"
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=abort -Cdebuginfo=0 -Coverflow-checks=no)
if [[ "$mode" == host ]]; then
    "$rustc" "${flags[@]}" -Ctarget-cpu=generic "$out/probe.rs" -o "$out/padding-bench-host"
elif [[ "$mode" == android-object ]]; then
    "$rustc" "${flags[@]}" --target aarch64-linux-android --emit=obj "$out/probe.rs" -o "$out/padding-bench-aarch64.o"
else
    : "${NDK:?Set NDK to verified official r27c directory}"
    grep -Eq '^Pkg.Revision[[:space:]]*=[[:space:]]*27\.2\.12479018[[:space:]]*$' "$NDK/source.properties"
    cc="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android29-clang"
    [[ -x "$cc" ]]
    "$rustc" "${flags[@]}" --target aarch64-linux-android -C "linker=$cc" -Clink-arg=-Wl,-z,max-page-size=16384 -Clink-arg=-Wl,-z,common-page-size=16384 -Crelocation-model=pic "$out/probe.rs" -o "$out/padding-bench-android-arm64"
    python3 "$here/check_elf.py" "$out/padding-bench-android-arm64"
fi
