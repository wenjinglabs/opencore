#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";: "${JAVAC:?verified javac}" "${NDK:?verified NDK}"
[[ $# == 2 || $# == 3 ]]||{ echo 'usage: run-profile.sh EXACT_025_HOST_PROOF OUT [CANDIDATE_HOST]' >&2;exit 2;}
host="$(realpath "$1")";out="$(realpath -m "$2")";[[ ! -e "$out" ]];mkdir -m700 "$out";mkdir "$out/classes" "$out/private"
[[ "$(sha256sum "$host/separate/libvoxelpreview.so"|cut -d' ' -f1)" == eb8ec04253988a3bb0ca1e242363aa5b703cf7a6ba5995b8d72d2f5a501bd6dd ]]
libs="$host/separate";if [[ $# == 3 ]];then libs="$(realpath "$3")";[[ "$(sha256sum "$libs/libvoxelpreview.so"|cut -d' ' -f1)" == 1c094f7cb5fa3bea0f0452734e03d0ab4b40aeb45ebed653dc7997fb54b5d233 ]];fi
include="$host/old100/include";[[ "$(sha256sum "$include/jni.h"|cut -d' ' -f1)" == 5df9074457c041b372f2c68ff646d6e8600cd673a223885e8df21c44c94ec667 ]]
cc -O2 -fPIC -shared -Wall -Wextra -Werror -I "$include" "$h/trace-gl.c" -ldl -lpthread -Wl,--no-as-needed -l:libGLESv2.so.2 -o "$out/librendertrace.so"
"$JAVAC" -encoding UTF-8 -cp "$host/old100/classes" -d "$out/classes" "$h/RenderTrace.java" "$h/ProfileActualFinite.java"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true LD_PRELOAD="$out/librendertrace.so" java -Xcheck:jni -ea -Djava.library.path="$out:$libs:$host/old100" -cp "$out/classes:$host/old100/classes" io.opencore.voxelpreview.ProfileActualFinite "$out/private" > "$out/profile.csv"
