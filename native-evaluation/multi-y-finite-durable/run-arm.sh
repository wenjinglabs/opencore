#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified Rust 1.97}" "${NDK_LLVM:?verified r27c}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
tmp="$(mktemp -d "$out/source.XXXXXXXX")";g="$tmp/generated"
python3 "$h/prepare.py" "$g"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-type cdylib --crate-name finite_pair_durable -C linker="$NDK_LLVM/aarch64-linux-android29-clang" -Clink-arg=-Wl,-z,max-page-size=16384 -Clink-arg=-Wl,-z,common-page-size=16384 -Clink-arg=-lGLESv3 -Clink-arg=-lEGL "$g/finite_main.rs" -o "$out/libfinite_pair_durable.so"
"$NDK_LLVM/llvm-strip" --strip-unneeded "$out/libfinite_pair_durable.so"
"$NDK_LLVM/llvm-readelf" -h -l -d --dyn-syms "$out/libfinite_pair_durable.so" >"$out/elf.txt"
python3 - "$out" <<'PY'
from pathlib import Path
import re,hashlib,sys
p=Path(sys.argv[1]);s=(p/'elf.txt').read_text();d=(p/'libfinite_pair_durable.so').read_bytes()
loads=re.findall(r'^\s+LOAD\s+.*',s,re.M);assert len(loads)==4 and all(v.endswith('0x4000')for v in loads)
assert 'AArch64' in s and 'finite_pair_durable_probe' in s and 'TEXTREL' not in s and 'openat' in s and 'renameat' in s and 'fsync' in s and 'flock' in s and 'syscall' in s
print(f'PASS isolated actual whole NWP2 durable ARM64 API29 link-only probe, real fsync/openat/renameat/flock/syscall imports, 4x16KiB LOAD, {len(d)} bytes SHA256={hashlib.sha256(d).hexdigest()}')
PY
