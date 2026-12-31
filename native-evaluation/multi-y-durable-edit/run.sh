#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified Rust 1.97}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
tmp="$(mktemp -d "$out/source.XXXXXXXX")";g="$tmp/generated"
python3 "$h/prepare.py" "$g"
f=(--edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg service_fault)
"$RUSTC" "${f[@]}" --test "$g/main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/tests"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/tests" --test-threads=1 --nocapture
# Exact previous scene gate on the generated additive controller/owner source.
# Only declare the new private modules; do not alter prior oracle code.
python3 - "$g" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])/'service_check.rs';s=p.read_text();a='mod original;mod presenter;mod service;'
assert s.count(a)==1;p.write_text(s.replace(a,a+'mod delta;mod generator;'))
PY
"$RUSTC" "${f[@]}" "$g/service_check.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/read-only-regression"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/read-only-regression"
