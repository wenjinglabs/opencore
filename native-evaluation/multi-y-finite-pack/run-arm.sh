#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified Rust 1.97}" "${NDK_LLVM:?verified r27c}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
tmp="$(mktemp -d "$out/source.XXXXXXXX")";g="$tmp/generated"
python3 "$h/prepare.py" "$g"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-type cdylib --crate-name multi_y_finite_pair -C linker="$NDK_LLVM/aarch64-linux-android29-clang" -Clink-arg=-Wl,-z,max-page-size=16384 -Clink-arg=-Wl,-z,common-page-size=16384 -Clink-arg=-lGLESv3 -Clink-arg=-lEGL "$g/finite_main.rs" -o "$out/libmulti_y_finite_pair.so"
"$NDK_LLVM/llvm-strip" --strip-unneeded "$out/libmulti_y_finite_pair.so"
"$NDK_LLVM/llvm-readelf" -h -l -d --dyn-syms "$out/libmulti_y_finite_pair.so" >"$out/elf.txt"
python3 - "$out" <<'PY'
from pathlib import Path
import re,hashlib,sys
p=Path(sys.argv[1]);s=(p/'elf.txt').read_text();d=(p/'libmulti_y_finite_pair.so').read_bytes()
loads=re.findall(r'^\s+LOAD\s+.*',s,re.M);assert len(loads)==4 and all(v.endswith('0x4000')for v in loads)
assert 'AArch64' in s and 'multi_y_finite_pair_probe' in s and 'TEXTREL' not in s
print(f'PASS isolated finite pack actual SWD2/NMOD1/NMIN ray/craft/pair ARM64 API29 link-only probe, 4x16KiB LOAD, {len(d)} bytes SHA256={hashlib.sha256(d).hexdigest()}')
PY
