# Sides three-arm CPU-only CLI for Android arm64 (not game/APK)

Built from committed `native-evaluation/experiments/mesher-followup/sides/{prepare.py,bench.rs,inline.patch,bitset.patch}` at OpenCore commit 74dbd0a5f2db17a71caa740d43a11b62c626ee2b. Pinned Starling MIT `97dd36553a67cbd7af3038603464f7725b9efaa0` sides.rs Git blob and SHA checked by committed prepare.py. No game assets, no external network in harness. Toolchain Rust 1.97.0/LLVM22.1.6 + verified official NDK r27c clang18.0.3 (Android29). All four PT_LOAD segments align 0x4000, no W+X, Android64 interpreter, PIE; only libc/libdl shared lib dependencies. Host oracle independently rerun: 2,315,264 mask triples, 98,304 view/every triples, 14,000 mixed fixture checks. No device execution or FPS claim.

Raw file 525816B SHA256 4748d4d7e23b1c99e38472607edae38224372400e6dd3db24a56c9925e1a149b.
Gzip 218299B SHA256 2cd165deb733d3ca6ef4eb7e44b8df5e929bac88893572adb3fbe928273f2468.
Generated harness SHA256 c2b9cd15ad27ff8f969a50ddf0ed942f1a9edeaecebd28deeee01f1e8c6f20cf.

Reproduce (provided verified local NDK and rust compiler, pinned source):
```sh
RUSTC=/path/to/rustc NDK=/path/to/android-ndk-r27c bash build.sh /path/to/opencore /path/to/sides.rs /path/to/build
```

Test on Android with ADB and shell-accessible binary:
```sh
adb push sides-bench-android-arm64 /data/local/tmp/sides-bench
adb shell chmod 700 /data/local/tmp/sides-bench
adb shell /data/local/tmp/sides-bench oracle > sides-oracle.txt
adb shell /data/local/tmp/sides-bench bench 16 6 > sides-device-quick.csv
# Optional longer balanced measurement:
adb shell /data/local/tmp/sides-bench bench 256 24 > sides-device-full.csv
```
Run quick then full if device remains cool. Return raw CSV and oracle text; phone model/OS and temperatures before/after, not any unique user identifier. CPU thread time only (not GPU, wall frame time or whole-game performance). No APK reinstall. Test uses synthetic scenes, three immutable alternatives A original / B inline / C bitset. Prior workload profiles are synthetic, not measured game workload weights.

Validate quick report against included same-profile host reference (42 rows):
```sh
python3 validate.py sides-device-quick.csv host-quick.csv
```
For full report use committed `native-evaluation/experiments/mesher-followup/sides/host.csv` reference (168 rows), and existing summarize.py for relative durations. Validator requires exact row keys/order/queries/ordered digest/callback count/fixture digest; positive reported timing. Does not authenticate actual phone or validate thermal conditions. Both host references self-tested. Oracle stdout expected:
```
oracle,mask_triples,2315264,view_and_every_triples,98304
mixed fixture triple checks,14000
```

## Handoff compatibility (32-cycle quick profile)

The delivered MeshBench ZIP Chinese instructions used `bench 32 6`, while
the original quick reference used `bench 16 6`. Both are valid: 42 rows,
64,000 or 32,000 queries per row respectively. The newly generated
`host-quick-32.csv` uses the same pinned three-arm harness (SHA256
`c2b9cd15ad27ff8f969a50ddf0ed942f1a9edeaecebd28deeee01f1e8c6f20cf`)
and Rust 1.97.0, executed on the x86_64 Dot host with `bench 32 6`.
Existing phone reports do not need to be repeated. The validator selects
the matching profile (16×6, 32×6, 256×24) automatically when no explicit
reference is passed:

```sh
python3 validate.py sides-report.csv
# or pass the exact corresponding host CSV as the second argument.
```

It rejects malformed CSV, inconsistent profiles, duplicates, nonpositive or
out-of-range timings, and changed deterministic fields even under Python -O.
Host reference times are not a phone measurement. It validates deterministic
trace and input identity, not timing authenticity or actual phone execution.
The shipped CLI only has A/B/C, not the later host-only four-arm D candidate.
