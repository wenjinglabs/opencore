#!/usr/bin/env bash
set -euo pipefail
[[ $# == 2 || $# == 4 ]]||{ echo "Usage: RUSTC=... CARGO=... bash run.sh absent-stage empty-results [explicit-closed-supported-marker prior-report.json]" >&2;exit 2; }
: "${RUSTC:?locked rustc}" "${CARGO:?locked cargo}"
here="$(cd "$(dirname "$0")"&&pwd)";cd "$here"
stage="$(realpath -m "$1")";out="$(realpath "$2")"
[[ ! -e "$stage" && -d "$out" && -z "$(ls -A "$out")" ]];mkdir "$stage"
export CARGO_TARGET_DIR="$stage/target"
sha256sum -c dependencies.sha256
"$CARGO" test --offline --locked --lib --bins >"$out/rust-tests.txt" 2>&1
"$CARGO" build --offline --locked --release >"$out/build.txt" 2>&1
python3 -B test_inspection.py --binary "$stage/target/release/atis-manual-inspection" >"$out/synthetic.json"
if [[ $# == 4 ]];then
 "$CARGO" build --manifest-path ../anvil-typed-import/Cargo.toml --offline --locked --release --bin anvil-import-codec-probe >"$out/reference-build.txt" 2>&1
 python3 -B actual_marker.py --inspector "$stage/target/release/atis-manual-inspection" --codec "$stage/target/release/anvil-import-codec-probe" --closed "$(realpath "$3")" --report "$(realpath "$4")" >"$out/actual-marker.json"
fi
python3 - "$out" "$stage" "$here/../.." <<'PY'
from pathlib import Path
import sys
out,stage,repo=map(lambda x:Path(x).resolve(),sys.argv[1:])
for p in out.glob('*.txt'):
 s=p.read_text().replace(str(stage),'<stage>').replace(str(repo),'<repo>');p.write_text(s)
PY
{ printf 'Host architecture ';uname -m
  printf 'Inspector ELF SHA ';sha256sum "$stage/target/release/atis-manual-inspection"|cut -d' ' -f1
  printf 'Inspector ELF size ';wc -c <"$stage/target/release/atis-manual-inspection"
  "$RUSTC" --version
} >"$out/host-build.txt"
