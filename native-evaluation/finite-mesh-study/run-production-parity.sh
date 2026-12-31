#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ $# != 4 ]]; then echo 'usage: OLD_HOST_DSO_DIR NEW_HOST_DSO_DIR TEMP_OUTPUT_DIR JNI_HEADER_DIR' >&2; exit 2; fi
old="$(realpath "$1")"; new="$(realpath "$2")"; mkdir "$3"; out="$(realpath "$3")"; inc="$(realpath "$4")"
mkdir "$out/classes" "$out/old" "$out/new"
# The same Java class bytes, utility test and host-only GL readback helper
# are used against both pinned actual production DSOs, not recompiled mocks.
"${JAVAC:-javac}" -encoding UTF-8 -cp "$new/classes" -d "$out/classes" ProductionParity.java
"${CC:-cc}" -Wall -Wextra -Werror -O2 -fPIC -shared -I "$inc" production-parity.c -l:libGLESv2.so.2 -Wl,--no-undefined -o "$out/libfiniteparity.so"
for tag in old new; do
  if [[ $tag == old ]]; then lib="$old"; else lib="$new"; fi
  EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "${JAVA:-java}" -Xcheck:jni "-Djava.library.path=$lib:$out" -cp "$out/classes:$new/classes" io.opencore.voxelpreview.ProductionParity "$out/$tag" "$out/$tag.bin"
done
cmp "$out/old.bin" "$out/new.bin"
sha256sum "$out/old.bin" "$out/new.bin"
