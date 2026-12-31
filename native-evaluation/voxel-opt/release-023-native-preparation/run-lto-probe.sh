#!/usr/bin/env bash
# Tiny cross-language capability probe only: no production build flags changed.
set -euo pipefail
[[ $# == 1 ]] || { echo "usage: $0 NEW_PRIVATE_OUT" >&2; exit 2; }
: "${RUSTC:?verified Rust compiler}" "${NDK:?verified NDK root}"
repo="$(cd "$(dirname "$0")/../../.." && pwd -P)"
parent="$(realpath "$(dirname "$1")")"; out="$parent/$(basename "$1")"
case "$out/" in "$repo/"*) echo "output must be outside source checkout" >&2; exit 2;; esac
(umask 077; mkdir "$out")
cat >"$out/rust.rs" <<'RS'
// Original tiny cross-language compiler capability probe, not game code.
#[unsafe(no_mangle)]
pub extern "C" fn opencore_lto_probe(a:u32,b:u32)->u32 { a.rotate_left(5).wrapping_add(b) }
RS
cat >"$out/c.c" <<'C'
#include <stdint.h>
extern uint32_t opencore_lto_probe(uint32_t,uint32_t);
uint32_t probe_c(uint32_t x){return opencore_lto_probe(x,17);}
C
llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
"$RUSTC" -vV >"$out/rust-version.txt"
"$llvm/clang" --version >"$out/clang-version.txt"
for mode in baseline plugin; do
 args=(); if [[ "$mode" == plugin ]]; then args=(-Clinker-plugin-lto); fi
 "$RUSTC" --edition=2024 -Copt-level=3 -Cpanic=abort --target aarch64-linux-android --crate-name ltoprobe --crate-type staticlib "${args[@]}" "$out/rust.rs" -o "$out/$mode.a"
 rc=0
 "$llvm/aarch64-linux-android29-clang" -O2 -shared -fPIC "$out/c.c" "$out/$mode.a" -ldl -lm -llog -Wl,--no-undefined -o "$out/$mode.so" >"$out/$mode.log" 2>&1 || rc=$?
 printf '%s link exit=%s\n' "$mode" "$rc"
 if [[ "$mode" == baseline ]]; then [[ "$rc" == 0 ]]; fi
 if [[ "$mode" == plugin ]]; then
   if [[ "$rc" != 0 ]]; then
     grep -E "Invalid attribute group entry|Producer:|Reader:" "$out/$mode.log" || :
     printf 'Plugin link not supported by this tested compiler pairing; no production change.\n'
   else
     printf 'Tiny link succeeded; this is not complete engine LTO or performance evidence.\n'
   fi
 fi
done
