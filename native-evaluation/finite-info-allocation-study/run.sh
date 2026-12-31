#!/usr/bin/env bash
set -euo pipefail
[[ $# == 4 ]]||{ echo "Usage: JAVAC=... ANDROID_JAR=... D8=... bash run.sh exact026-signed.apk prior-authority-study-A-host-dir absent-stage-root empty-output-dir" >&2;exit 2; }
: "${JAVAC:?locked javac}" "${ANDROID_JAR:?SDK35 android.jar}" "${D8:?SDK35 d8}"
here="$(cd "$(dirname "$0")"&&pwd)";cd "$here"
apk="$(realpath "$1")";host="$(realpath "$2")";stage="$(realpath -m "$3")";out="$(realpath "$4")"
[[ ! -e "$stage" && -d "$out" && -z "$(ls -A "$out")" ]];mkdir "$stage"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
python3 prepare.py "$apk" "$host" "$stage/gen" >"$out/source-check.txt"
python3 - "$stage" >"$out/raw-prefix.txt" <<'PYTHON'
from pathlib import Path
import sys,hashlib
p=Path(sys.argv[1]);a=(p/'gen/A/FiniteScene3DInfo.java').read_bytes();b=(p/'gen/B/FiniteScene3DInfo.java').read_bytes()
assert a.endswith(b'}\n') and b.startswith(a[:-2])
pred=b'return durable(a)&&cpu(a,expected)&&rendering(a)?new FiniteScene3DInfo(a):null;'
assert a.count(pred)==1 and b.count(pred)==2
print('PASS exact original Info prefix',len(a)-2,'bytes; predicate A once B exact two; A',hashlib.sha256(a).hexdigest(),'B',hashlib.sha256(b).hexdigest())
PYTHON
sha256sum -c regression-source.sha256
git -C ../.. show b6b356e153dfa37c1ab32e09f7b16fe8c97c0512:native-evaluation/voxel-opt/android/src/io/opencore/voxelpreview/FiniteScene3DPreview.java >"$stage/FiniteScene3DPreview.java"
launch(){ local v="$1" cpu="$2" class="$3";shift 3;taskset -c "$cpu" java -XX:-UsePerfData -Xcheck:jni -ea "-Djava.library.path=$host" -cp "$stage/$v/classes:$host/classes" "io.opencore.voxelpreview.$class" "$@"; }
for v in A B;do
 mkdir -p "$stage/$v/classes" "$stage/$v/sdk" "$stage/$v/dex" "$stage/$v/oracle-fixtures"
 extra=();if [[ "$v" == B ]];then extra=(NativeReadGuardTest.java NativeRouteGuardTest.java);fi
 "$JAVAC" -cp "$host/classes" -d "$stage/$v/classes" "$stage/gen/$v/"*.java InfoAllocationBench.java "${extra[@]}"
 "$JAVAC" -encoding UTF-8 -source 8 -target 8 -cp "$ANDROID_JAR" -d "$stage/$v/sdk" "$stage/gen/$v/"*.java "$stage/FiniteScene3DPreview.java" >"$out/sdk-$v.txt" 2>&1
 echo "PASS exact selected generated Java8 Android SDK35 $(find "$stage/$v/sdk" -name '*.class'|wc -l) classes" >>"$out/sdk-$v.txt"
 mapfile -t a < <(find "$stage/$v/sdk" -name '*.class'|sort)
 "$D8" --min-api 29 --lib "$ANDROID_JAR" --output "$stage/$v/dex" "${a[@]}"
 printf '%s %sB SHA %s\n' "$v" "$(wc -c <"$stage/$v/dex/classes.dex")" "$(sha256sum "$stage/$v/dex/classes.dex"|cut -d' ' -f1)" >>"$out/dex.txt"
 launch "$v" 6 InfoAllocationBench oracle "$stage/$v/oracle-fixtures" "$stage/$v/oracle.bin" >"$out/oracle-$v.txt"
done
a="$stage/A/sdk/io/opencore/voxelpreview/FiniteScene3DPreview.class";b="$stage/B/sdk/io/opencore/voxelpreview/FiniteScene3DPreview.class"
cmp "$a" "$b";printf 'Exact SDK native binder class A/B SHA %s\n' "$(sha256sum "$a"|cut -d' ' -f1)" >>"$out/dex.txt"
cmp "$stage/A/oracle.bin" "$stage/B/oracle.bin";cmp "$out/oracle-A.txt" "$out/oracle-B.txt"
wc -c <"$stage/A/oracle.bin" >"$out/oracle-bytes.txt";sha256sum "$stage/A/oracle.bin"|cut -d' ' -f1 >"$out/oracle-sha256.txt"
for test in NativeReadGuardTest NativeRouteGuardTest;do mkdir "$stage/B/$test";launch B 6 "$test" "$stage/B/$test" >"$out/$test.txt";done
for cpu in 5 7;do python3 run_bench.py "$stage" "$host" "$cpu" >"$out/host-cpu$cpu.csv";done
python3 summarize.py "$out/host-cpu5.csv" "$out/host-cpu7.csv" >"$out/host-summary.csv"
for v in A B;do
 "$JAVAC" -cp "$stage/$v/classes:$host/classes" -d "$stage/$v/classes" ../multi-y-editable-ui-3d/EditableScene3DInfoTest.java ../multi-y-finite-ui/FiniteScene3DInfoTest.java ../multi-y-finite-ui/FiniteScene3DManualSessionTest.java ../multi-y-finite-ui/FiniteScene3DManualSessionHostTest.java >"$out/inherited-build-$v.txt" 2>&1
 echo 'PASS inherited parser, fake route and actual host session compilation' >>"$out/inherited-build-$v.txt"
 mkdir "$stage/$v/manual-host"
 { launch "$v" 3 FiniteScene3DInfoTest;launch "$v" 3 FiniteScene3DManualSessionTest;launch "$v" 3 FiniteScene3DManualSessionHostTest "$stage/$v/manual-host"; } >"$out/inherited-$v.txt"
done
