#!/usr/bin/env bash
# Fresh source-only actual selected .25 binder comparison; no production edit.
set -euo pipefail
[[ $# == 3 ]] || { echo "Usage: RUSTC=... NDK_LLVM=... JAVAC=... bash run.sh exact-025-Core-Next.zip absent-stage-root existing-empty-output-dir" >&2; exit 2; }
here="$(cd "$(dirname "$0")"&&pwd)"
archive="$(realpath "$1")"; stage="$(realpath -m "$2")"; out="$(realpath "$3")"
[[ -d "$out" && -z "$(ls -A "$out")" && ! -e "$stage" ]]
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
python3 "$here/prepare.py" "$archive" "$stage"
python3 "$here/source_check.py" "$stage" >"$out/shared-source-check.txt"
for v in A F P;do bash "$here/build.sh" "$stage" "$v" host >"$out/build-host-$v.txt" 2>&1;done
launch(){
 local v="$1" cpu="$2" class="$3";shift 3
 local o="$stage/$v/host"
 taskset -c "$cpu" java -XX:-UsePerfData -Xcheck:jni -ea "-Djava.library.path=$o" -cp "$o/classes" "io.opencore.voxelpreview.$class" "$@"
}
for v in A F;do
 launch "$v" 2 AuthorityJniBench oracle "$(mktemp -d "$stage/$v/oracle-fixtures.XXXX")" "$stage/$v/oracle.bin" >"$out/oracle-$v.txt"
done
cmp "$stage/A/oracle.bin" "$stage/F/oracle.bin"
cmp "$out/oracle-A.txt" "$out/oracle-F.txt"
wc -c <"$stage/A/oracle.bin" >"$out/oracle-bytes.txt"
sha256sum "$stage/A/oracle.bin"|cut -d' ' -f1 >"$out/oracle-sha256.txt"
for cpu in 5 7;do
 echo 'route,ops,java_info,java_control,accepted,stale,native_info,native_control,horizons,owners,keys,entries,digest' >"$out/profile-cpu$cpu.csv"
 printf '%s 1000\n' info_only info_checked step_pre look_pre mixed_pre step_post mixed_checked stale_pre stale_cached|
 launch P "$cpu" AuthorityJniBench profile "$(mktemp -d "$stage/P/count-fixtures.XXXX")" >>"$out/profile-cpu$cpu.csv"
done
for cpu in 5 7;do python3 "$here/run_bench.py" "$stage" "$cpu" >"$out/host-cpu$cpu.csv";done
python3 "$here/summarize.py" "$out/host-cpu5.csv" "$out/host-cpu7.csv" >"$out/host-summary.csv"
python3 "$here/verify_profile.py" "$out" >"$out/profile-verify.txt"
for v in A F;do
 { launch "$v" 3 Finite3DHostTest "$(mktemp -d "$stage/$v/reg-semantic.XXXX")"
 launch "$v" 3 ReviewerFiniteProfiles "$(mktemp -d "$stage/$v/reg-profiles.XXXX")"; } >"$out/regress-$v.txt" 2>&1
 bash "$here/build.sh" "$stage" "$v" arm >"$out/build-arm-$v.txt" 2>&1
 grep -E 'Class:|Type:|Machine:|GNU_STACK| LOAD |NEEDED|TEXTREL' "$stage/$v/arm/elf.txt" >"$out/arm-$v.txt"
 [[ $(grep -Ec 'GNU_STACK.*RW  +0x0' "$out/arm-$v.txt") == 1 ]]
 cat "$stage/$v/arm/exports.txt" >>"$out/arm-$v.txt"
done
sha256sum "$stage/source-closure.sha256" "$stage/source-modes.tsv" | sed "s|$stage/||" >"$out/closure.txt"
{ uname -m; java -version 2>&1; "$RUSTC" --version; "$NDK_LLVM/aarch64-linux-android29-clang" --version|head -2; } >"$out/tools.txt"
