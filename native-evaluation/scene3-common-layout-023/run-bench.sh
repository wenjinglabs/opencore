#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";: "${RUSTC:?}"
stage="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
python3 "$h/prepare.py" "$stage" "$out/scene"
for v in shared compact;do
 g="$out/scene/$v";cp "$h/../scene3-common-023/readonly-probe.rs" "$g/readonly-probe.rs";cp "$h/edit-probe.rs" "$g/edit-probe.rs"
 for name in read edit;do
   f="$g/edit-probe.rs";args=();if [[ "$name" = read ]];then f="$g/readonly-probe.rs";args+=(--cfg common_editor);fi
   "$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --crate-name "${name}_probe" "${args[@]}" "$f" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/$name-$v"
 done
done
# Untimed exact edit trace, every pose/receipt and complete samples/worlds
# as defined in source; not CPU/peak memory evidence.
for mode in edit-step edit-ray edit-cold edit-open;do
 for v in shared compact;do "$out/edit-$v" "$mode" "$out/$mode.$v.trace" >"$out/$mode.$v.meta";done
 cmp "$out/$mode.shared.trace" "$out/$mode.compact.trace"
 printf 'exact %s: %s bytes %s\n' "$mode" "$(stat -c%s "$out/$mode.shared.trace")" "$(sha256sum "$out/$mode.shared.trace"|cut -d' ' -f1)"
done
python3 "$h/bench.py" "$out" "$out/results"
