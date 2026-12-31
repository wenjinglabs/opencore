#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified Rust}"
if [[ $# != 2 ]];then echo 'usage: run-readonly-bench.sh EXACT_STAGE OUT' >&2;exit 2;fi
stage="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
python3 "$h/prepare.py" "$stage" "$out/scene"
for v in readonly shared;do 
 g="$out/scene/$v";cp "$h/readonly-probe.rs" "$g/readonly-probe.rs"
 args=();if [[ "$v" = shared ]];then args+=(--cfg common_editor);fi
 "$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --crate-name readonly_probe "${args[@]}" "$g/readonly-probe.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/$v"
done
python3 "$h/bench-readonly.py" "$out/readonly" "$out/shared" "$out/results"
