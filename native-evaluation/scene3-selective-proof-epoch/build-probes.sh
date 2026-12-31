#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";: "${RUSTC:?}"
root="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
python3 "$h/prepare.py" "$root" "$out/gen"
for route in readonly edit3;do
 short=ro;args=(--cfg service_fault);if [[ "$route" = edit3 ]];then short=ed;args+=(--cfg editable_route);fi
 for arm in A B;do
  g="$out/gen/$route";if [[ "$arm" = B ]];then g="$g-B";fi
  cp "$h/bench.rs" "$g/selective-bench.rs";cat "$h/inspect-proof.rs" >>"$g/presenter.rs"
  "$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --crate-name selective_epoch_probe "${args[@]}" "$g/selective-bench.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/$short-$arm"
 done
done
