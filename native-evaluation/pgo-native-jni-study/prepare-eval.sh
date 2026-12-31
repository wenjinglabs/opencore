#!/usr/bin/env bash
set -euo pipefail
h=$(cd "$(dirname "$0")"&&pwd);: "${JAVAC:?verified JDK21 javac}"
[[ $# == 2 ]]||{ echo 'usage: prepare-eval.sh EXACT_025_HOST_PROOF OUT' >&2;exit 2;}
old=$(realpath "$1");out=$(realpath -m "$2");[[ ! -e "$out" ]];mkdir -m700 "$out";mkdir "$out/classes"
(cd "$old/old100/classes";sha256sum -c "$h/results/training-classes.sha256" >/dev/null)
helper="$h/../scene3-transient-upload-study/BenchActualFinite.java";[[ "$(sha256sum "$helper"|cut -d' ' -f1)" == 4837075d208acc69a38f87649d6392bbac59d7c9d95fd249d8b2677b662078eb ]]
"$JAVAC" -encoding UTF-8 -cp "$old/old100/classes" -d "$out/classes" "$helper" "$h/PgoHeldout.java"
cc -Wall -Wextra -Werror -O2 -fPIC -shared -I "$old/old100/include" "$h/legacy-pixels.c" -l:libGLESv2.so.2 -l:libEGL.so.1 -Wl,--no-undefined -o "$out/libpgoeval.so"
