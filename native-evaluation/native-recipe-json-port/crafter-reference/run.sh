#!/usr/bin/env bash
# Explicitly authorized existing local server jar; creates fresh disposable
# directories OUTSIDE source tree. No download, client or assets.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified local Rust compiler}"
: "${CARGO:?verified local Cargo}"
if [[ $# != 3 || "$1" != --accept-eula ]];then echo "usage: run.sh --accept-eula PINNED_LOCAL_SERVER_JAR NEW_PRIVATE_OUTPUT_DIR" >&2;exit 2;fi
jar="$(realpath "$2")";out="$(realpath -m "$3")"
python3 -B - "$here" "$out" <<'PYGUARD'
from pathlib import Path
import sys
repo=Path(sys.argv[1]).resolve().parent.parent.parent
out=Path(sys.argv[2])
if not out.is_absolute() or out.resolve()!=out or out.is_relative_to(repo) or out.exists() or out.is_symlink():
    raise SystemExit("new private output must be canonical outside source repo")
PYGUARD
mkdir -m700 "$out"
mkdir -m700 "$out/custom" "$out/no-pack"
for mode in custom no-pack;do
 python3 -B "$here/crafter_fixture.py" --jar "$jar" --work-dir "$out/$mode" --mode "$mode" --accept-eula > "$out/private-$mode.json"
done
export RUSTC CARGO_TARGET_DIR="$out/native-build"
"$CARGO" build --offline --locked --release --manifest-path "$here/native/Cargo.toml"
python3 -B "$here/verify_report.py" --custom-report "$out/private-custom.json" --custom-work "$out/custom" --baseline-report "$out/private-no-pack.json" --baseline-work "$out/no-pack" --native "$CARGO_TARGET_DIR/release/native-crafter-reference" > "$out/sanitized-actual.json"
(cd "$here" && python3 -B -m unittest -v test_fixture)
if [[ "${ARM:-0}" == 1 ]];then
 : "${NDKBIN:?verified NDK LLVM toolchain bin}"
 export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDKBIN/aarch64-linux-android29-clang"
 "$CARGO" build --offline --locked --release --manifest-path "$here/native/Cargo.toml" --target aarch64-linux-android
 "$NDKBIN/llvm-readelf" -h "$CARGO_TARGET_DIR/aarch64-linux-android/release/native-crafter-reference" | grep -E 'Machine:|Class:'
fi
