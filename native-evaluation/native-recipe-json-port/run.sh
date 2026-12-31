#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${RUSTC:?trusted local Rust 1.97.0}"
: "${CARGO:?trusted local Cargo}"
: "${OUT:?new empty scratch output directory}"
mkdir -p "$OUT"; OUT="$(realpath "$OUT")"
[[ -z "$(find "$OUT" -mindepth 1 -maxdepth 1 -print -quit)" ]]
export RUSTC CARGO_TARGET_DIR="$OUT/target"
"$CARGO" build --locked --offline --release
bin="$CARGO_TARGET_DIR/release/native-recipe-json-port"
fp="$("$bin" fingerprint fixtures/pack.nmod)"
python -B - "$fp" <<'PY'
import json,sys
assert json.load(open("fixtures/map.json"))["pack_fingerprint"]==sys.argv[1]
PY
python -B import_recipe.py --map fixtures/map.json --recipe bridge_demo:shaped=fixtures/bridge_shaped.json --recipe bridge_demo:shapeless=fixtures/bridge_shapeless.json > "$OUT/candidate.nrecipe"
cmp "$OUT/candidate.nrecipe" results/candidate.nrecipe
"$bin" fixture fixtures/pack.nmod "$OUT/candidate.nrecipe"
NATIVE_RECIPE_VALIDATOR="$bin" python -B -m unittest -v test_import
if [[ ${ARM:-0} == 1 ]]; then
  : "${NDK:?verified Android NDK r27c}"
  export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android29-clang"
  "$CARGO" build --locked --offline --release --target aarch64-linux-android
  "$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf" -h "$CARGO_TARGET_DIR/aarch64-linux-android/release/native-recipe-json-port" | grep -E 'Class:|Machine:'
  echo "PASS ARM64 API29 validator cross-link; not executed on Android"
fi
