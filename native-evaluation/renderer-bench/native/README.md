# Renderer isolated Rust phone benchmark native runner

Compile from the supplied source only, no network access:
```sh
export RUSTC=/verified/rust/bin/rustc
export NDK=/verified/android-ndk-r27c
./build.sh host /tmp/renderer-host
/tmp/renderer-host/rendererbench-host 0 0 > padding-quick.json
/tmp/renderer-host/rendererbench-host 1 0 > sides-quick.json
./build.sh android /tmp/renderer-native
```
The Android shared library (librendererbench.so) is ARM64 API29+ with 16KiB
ELF alignment. The only public JNI symbol is nativeRun for
io.opencore.rendererbench.MainActivity. Tests run synchronously on the caller's
thread, so use a background worker. Native return values are restricted to
ASCII JSON; Rust catches assertion/clock panics and returns a status:error
object, never a partial successful report. A catastrophic OOM still may
terminate the process; caller should not treat interruption as success.
Invalid suite/profile inputs return status:error without running work.

Suite 0 padding: 7,680 independent oracle cases and 61,440,000 checked padded
cells per variant, and exact scheduled output equality (64 masks x 3 heights)
for all 12 cases. Timed fills only. Quick: 192 fills/sample, six alternating
AB/BA recorded pairs, two additional discarded warm-ups. Full: 1,024 fills,
12 recorded pairs.

Suite 1 sides: 2,315,264 mask triples, 98,304 view/every triples and 14,000 mixed
fixture triple comparisons. Seven workloads; raw prior-format CSV in JSON.
Quick: legacy 16 cycles x6 balanced order samples (32,000 queries/sample),
compatible with mesher-device/sides-android/host-quick.csv. Earlier shipped
ZIP also supported 32 cycles x6, a different quick profile; use matching
16-cycle historical reference for this APK. Full: 256 cycles x24 (512,000
queries/sample), matches mesher-followup/sides/host.csv. One whole suite
call, no stdout redirection/subprocess. The reported wall elapsed includes
oracle and timing; only individual native thread CPU samples measure algorithm
work. Oracle failures abort report, not publish timings.

Both suites are CPU microbenchmarks of genuine historical algorithm code on
invented inputs. They do not measure game FPS, GPU utilization, actual
rendering, memory RSS or power/heat. Runtime varies with device. Full profile
may take considerably longer than quick. No runtime network or game assets.
