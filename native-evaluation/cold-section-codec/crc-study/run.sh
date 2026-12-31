#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
RUSTC=${RUSTC:-rustc}
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
# Generate exactly same codec source with only checksum body varied. Nested
# registry path absolute in temp only; no duplicated source in repo.
python3 - "$TMP" <<'PY'
import pathlib,sys,re
tmp=pathlib.Path(sys.argv[1]);src=pathlib.Path("../codec.rs").read_text()
start=src.find("const fn make_crc()")
if start<0:
 start=src.index('#[path="crc.rs"]')
end=src.index('/// Prefer fill + patch',start)
reg=pathlib.Path("../../state-registry-v2/registry.rs").resolve()
for name,method in [('base','byte'),('slice4','four'),('slice8','eight')]:
 text=src[:start]+f"pub(crate) fn crc32(b:&[u8])->u32{{crate::portable::{method}(b)}}\n"+src[end:]
 text=text.replace('../state-registry-v2/registry.rs',str(reg))
 (tmp/(name+".rs")).write_text(text)
PY
cp bench.rs portable.rs "$TMP/"
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 "$TMP/bench.rs" -o "$TMP/bench"
if [[ -n "${CPU:-}" ]]; then taskset -c "$CPU" "$TMP/bench" >"${OUT:-host-reproduced.csv}"
else "$TMP/bench" >"${OUT:-host-reproduced.csv}"; fi
"$RUSTC" --edition=2024 -Copt-level=3 --test tests.rs -o "$TMP/tests"
"$TMP/tests"
if [[ "${ARM64:-0}" == 1 ]]; then
 "$RUSTC" --edition=2024 -Copt-level=3 --crate-type=lib --emit=obj --target=aarch64-linux-android arm_probe.rs -o "$TMP/arm.o"
 file "$TMP/arm.o"
 if [[ -n "${OBJDUMP:-}" ]]; then "$OBJDUMP" -dr --demangle "$TMP/arm.o" >"${DISASM_OUT:-arm-disassembly-reproduced.txt}"; fi
fi
