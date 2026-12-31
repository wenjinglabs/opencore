#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${RUSTC:?verified Rust compiler}"
if [[ $# != 1 ]]; then echo 'usage: run.sh OUTDIR' >&2; exit 2; fi
mkdir "$1";out="$(realpath "$1")"
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1)
link=(-Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1)
"$RUSTC" "${flags[@]}" --cfg cert_oracle verify-cert.rs -o "$out/cert-verify"
"$RUSTC" "${flags[@]}" verify.rs "${link[@]}" -o "$out/gles-verify"
"$RUSTC" "${flags[@]}" bench.rs "${link[@]}" -o "$out/bench"
"$out/cert-verify" > "$out/cert.txt"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
"$out/gles-verify" > "$out/gles.txt"
if [[ "${CPU:-}" ]]; then taskset -c "$CPU" "$out/bench" > "$out/host.csv"; else "$out/bench" > "$out/host.csv";fi
