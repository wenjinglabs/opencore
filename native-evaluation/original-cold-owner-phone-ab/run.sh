#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${RUSTC:?verified rustc}"
: "${NDK_BIN:?verified Android NDK LLVM bin}"
: "${JAVAC:?verified javac}"
: "${ANDROID_JAR:?verified SDK android.jar}"
[[ $# == 1 ]]||{ echo "usage RUSTC=... NDK_BIN=... JAVAC=... ANDROID_JAR=... VERIFY_CPU=3 run.sh fresh-scratch-dir" >&2;exit 2;}
ROOT=$(realpath -m "$1");[[ ! -e "$ROOT" ]]||{ echo "fresh nonexistent directory required" >&2;exit 2;}
cpu=${VERIFY_CPU:-3};JAVA=${JAVA:-java}
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1)
python3 prepare.py "$ROOT"
taskset -c "$cpu" "$RUSTC" "${flags[@]}" "$ROOT/main.rs" -o "$ROOT/cold-owner-ab"
taskset -c "$cpu" "$ROOT/cold-owner-ab" full >"$ROOT/host-full.json"
taskset -c "$cpu" "$ROOT/cold-owner-ab" quick >"$ROOT/host-quick.json"
taskset -c "$cpu" "$RUSTC" "${flags[@]}" --cfg alloc_probe "$ROOT/main.rs" -o "$ROOT/cold-owner-ab-alloc"
taskset -c "$cpu" "$ROOT/cold-owner-ab-alloc" full >"$ROOT/host-alloc-full.json"
python3 make_reference.py "$ROOT/host-full.json" >"$ROOT/reference.json"
sha256sum "$ROOT/reference.json"|awk '{print $1}' >"$ROOT/reference-sha256.txt"
for f in host-full host-quick host-alloc-full;do python3 verify_report.py "$ROOT/$f.json" "$ROOT/reference.json" >"$ROOT/$f-validation.txt";done
python3 test_report.py "$ROOT" >"$ROOT/report-tests.txt"
taskset -c "$cpu" "$RUSTC" "${flags[@]}" "$ROOT/scene_gate.rs" -o "$ROOT/scene-gate"
for v in A F;do taskset -c "$cpu" "$ROOT/scene-gate" "$v" >"$ROOT/$v-state.bin" 2>"$ROOT/scene-$v.txt";done
cmp "$ROOT/A-state.bin" "$ROOT/F-state.bin"
sha256sum "$ROOT/A-state.bin"|awk '{print $1}' >"$ROOT/scene-state-sha256.txt"
grep -qx f7f28d0099235bfeb2d57135f9701af1aa0f0cdeeea02164d74de00171a1e6f5 "$ROOT/scene-state-sha256.txt"
cp tests/scope_gate.rs "$ROOT/"
taskset -c "$cpu" "$RUSTC" --edition=2024 -Awarnings -Copt-level=3 --test "$ROOT/scope_gate.rs" -o "$ROOT/scope-gate"
taskset -c "$cpu" "$ROOT/scope-gate" --test-threads=1 >"$ROOT/scope-gate.txt"
mkdir -p "$ROOT/jni-include" "$ROOT/classes" "$ROOT/android-classes"
cp "$NDK_BIN/../sysroot/usr/include/jni.h" "$ROOT/jni-include/jni.h"
taskset -c "$cpu" "$RUSTC" "${flags[@]}" --crate-type staticlib -C relocation-model=pic "$ROOT/ffi.rs" -o "$ROOT/libcoldowner.a"
cc -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -fvisibility=hidden -I"$ROOT/jni-include" jni.c "$ROOT/libcoldowner.a" -Wl,--no-undefined,--exclude-libs,ALL -ldl -lpthread -lm -o "$ROOT/libcoldowner_ab.so"
"$JAVAC" -source 8 -target 8 -Xlint:-options -d "$ROOT/classes" NativeColdOwner.java HostJniCheck.java
taskset -c "$cpu" "$JAVA" -Xcheck:jni -Djava.library.path="$ROOT" -cp "$ROOT/classes" io.opencore.coldownerbench.HostJniCheck >"$ROOT/host-jni.txt"
"$JAVAC" -source 8 -target 8 -Xlint:-options -cp "$ANDROID_JAR" -d "$ROOT/android-classes" NativeColdOwner.java AndroidColdOwner.java
find "$ROOT/android-classes" -name '*.class'|sed "s|$ROOT/android-classes/||"|sort >"$ROOT/android-sdk-classes.txt"
taskset -c "$cpu" "$RUSTC" "${flags[@]}" --target aarch64-linux-android -C linker="$NDK_BIN/aarch64-linux-android29-clang" -C link-arg=-Wl,-z,max-page-size=16384 "$ROOT/main.rs" -o "$ROOT/cold-owner-ab-android"
taskset -c "$cpu" "$RUSTC" "${flags[@]}" --cfg alloc_probe --target aarch64-linux-android -C linker="$NDK_BIN/aarch64-linux-android29-clang" -C link-arg=-Wl,-z,max-page-size=16384 "$ROOT/main.rs" -o "$ROOT/cold-owner-ab-alloc-android"
taskset -c "$cpu" "$RUSTC" "${flags[@]}" --target aarch64-linux-android --crate-type staticlib -C relocation-model=pic "$ROOT/ffi.rs" -o "$ROOT/libcoldowner-android.a"
"$NDK_BIN/aarch64-linux-android29-clang" -std=c11 -Wall -Wextra -Werror -O2 -fPIC -shared -fvisibility=hidden jni.c "$ROOT/libcoldowner-android.a" -Wl,--no-undefined,--exclude-libs,ALL,-z,max-page-size=16384 -ldl -lm -llog -o "$ROOT/libcoldowner_ab-android.so"
{ for f in cold-owner-ab-android cold-owner-ab-alloc-android libcoldowner_ab-android.so;do
 echo "$f";stat -c '%s bytes' "$ROOT/$f";"$NDK_BIN/llvm-readelf" -h -l -d -Ws "$ROOT/$f"|grep -E 'Machine:|LOAD|INTERP|NEEDED|Java_io_opencore_coldownerbench_NativeColdOwner_nativeRun';sha256sum "$ROOT/$f"|cut -d' ' -f1;done; } >"$ROOT/arm-build.txt"
"$NDK_BIN/llvm-nm" -D --defined-only "$ROOT/libcoldowner_ab-android.so" >"$ROOT/arm-jni-exports.txt"
# NO adb/device install or execution; generated Android files are artifacts only.
