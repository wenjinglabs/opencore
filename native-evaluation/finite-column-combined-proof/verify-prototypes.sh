#!/usr/bin/env bash
# Compile actual current .27 Java declarations to JNI headers, then
# typecheck exact A/C C wrappers against those headers with NDK Clang.
# No dex, app package, install or signing.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../.."&&pwd)"
: "${JAVAC:?verified javac}" "${ANDROID_JAR:?verified SDK35}" "${NDK:?verified NDK}"
[[ $# == 4 ]]||{ echo 'usage: verify-prototypes.sh A C1 C2 FRESH_OUT';exit 2;}
out="$(realpath -m "$4")";[[ ! -e "$out" ]]||exit 2;mkdir -p "$out/classes" "$out/headers"
r="$repo/native-evaluation/voxel-opt/release-025-native-preparation/results"
# This study intentionally tests the actual .27 app source declarations
# without adding the app to the native-only closure.
src="$repo/native-evaluation/voxel-opt/android/src"
find "$src" -type f -name '*.java'|LC_ALL=C sort >"$out/java-list"
(cd "$src";find . -type f -name '*.java' -print0|sort -z|xargs -0 sha256sum) >"$out/java-source.sha256"
"$JAVAC" -encoding UTF-8 -source 8 -target 8 -cp "$ANDROID_JAR" -d "$out/classes" -h "$out/headers" @"$out/java-list"
python3 - "$out/headers" "$r/exports126.txt" "$out/prototypes.txt" <<'PY'
from pathlib import Path
import re,sys
d,exp,out=map(Path,sys.argv[1:]);s={}
for p in sorted(d.glob('*.h')):
 for ret,n,args in re.findall(r'JNIEXPORT\s+(\w+)\s+JNICALL\s+(Java_\w+)\s*\(([^)]+)\)\s*;',p.read_text(),re.M):
  assert n not in s;s[n]=ret+'('+','.join(x.strip()for x in args.split(','))+')'
assert set(s)==set(exp.read_text().splitlines())and len(s)==126,(len(s),set(s)^set(exp.read_text().splitlines()))
out.write_text(''.join(f'{n} {s[n]}\n'for n in sorted(s)))
print('PASS actual .27 javac -h exactly126 native prototypes')
PY
llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin";inc=();while IFS= read -r f;do inc+=(-include "$f");done < <(find "$out/headers" -name '*.h'|sort)
for p0 in "${@:1:3}";do
 p="$(realpath "$p0")";ne="$p/source/native-evaluation";ro="$(realpath "$(cat "$p/readonly-pointer")")";f="$(realpath "$(cat "$p/generated-pointer")")"
 wrappers=("$ne/voxel-opt/native/jni.c" "$ne/streaming-android-preview/native/jni.c" "$ne/streaming-editable-android/native/jni.c" "$ro/jni.c" "$ne/multi-y-editable-jni/native/jni.c" "$f/jni.c")
 for c in "${wrappers[@]}";do "$llvm/aarch64-linux-android29-clang" -Wall -Wextra -Werror -fsyntax-only "${inc[@]}" "$c";done
 echo "PASS six actual ARM JNI C wrappers typecheck against all126 current .27 Java headers: $(basename "$p")"
done
