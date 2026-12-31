#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)";p="$(dirname "$here")";out="$(mktemp -d)";trap 'rm -rf "$out"' EXIT
cd "$p";sha256sum -c "$here/pins.sha256"
python3 "$p/section-stream-budget-3d/prepare.py" "$out/generated"
cat "$p/section-batch-edit-3d/extension.rs" >> "$out/generated/owner.rs"
cat "$p/section-stream-budget-3d/budget.rs" "$here/batch_budget.rs" > "$out/generated/budget.rs"
# Redirect only the generated module to the exact source copy plus additive extension.
python3 - "$out/generated/owner.rs" "$p/section-stream-budget-3d/budget.rs" <<'PY'
from pathlib import Path
import json,sys
p=Path(sys.argv[1]);s=p.read_text();a="#[path="+json.dumps(sys.argv[2])+"]mod budget;"
assert s.count(a)==1
p.write_text(s.replace(a,'#[path="budget.rs"]mod budget;'))
PY
cp "$here/verify.rs" "$out/generated/"
"${RUSTC:?verified compiler}" --edition=2024 -C opt-level=3 -Awarnings "$out/generated/verify.rs" -o "$out/verify"
"$out/verify"
