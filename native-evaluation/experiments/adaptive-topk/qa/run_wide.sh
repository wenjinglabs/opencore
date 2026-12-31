#!/bin/sh
set -eu
R=$(pwd);S=$R/launcher-core/native-evaluation/phone-bench/native/src;Q="$R"/adaptive-topk/qa
for pair in "adaptive-topk/dev1/adaptive.rs dev1" "adaptive-topk/dev1/adaptive_reentry.rs reentry" "adaptive-topk/dev2/batch.rs dev2" "adaptive-topk/dev2/lanes.rs lanes"; do set -- $pair; BASE="$S/bounded_a.inc.rs" V1="$S/bounded_b.inc.rs" VARIANT="$R/$1" ADAPTER="$Q/$2.inc" "$R/apk-tools/rust/bin/rustc" --edition=2024 -C opt-level=2 -C overflow-checks=yes "$Q/wide.rs" -o "$Q/wide-$2"; "$Q/wide-$2"; done
