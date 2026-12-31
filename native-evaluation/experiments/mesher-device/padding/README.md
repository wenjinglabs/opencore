# Standalone Android ARM64 padding A/B test

Portable CLI for the earlier **inline** candidate (not the rejected cold-function experiment). Fixed historical Starling 97dd36553a67cbd7af3038603464f7725b9efaa0. `prepare.py` checks exact upstream and patch blob digests, then extracts the real paired Padded::fill implementations, palette, light and chunk accessors. The harness uses invented fixtures only. No game assets, no packaged APK, no data upload/network access in the resulting CLI and no phone auto-install. The linked binary is available in the standalone ZIP. Dot cloud cross-linked using pinned Rust 1.97.0 and NDK r27c; 4/4 PT_LOAD align 0x4000, valid executable entry, /system/bin/linker64. Device execution remains unverified.

### Build

Requires Rust 1.97.0 (including `aarch64-linux-android` rust-std), official NDK r27c on Linux x86_64, Python 3 and patch. The same official archive SHA256/size pins as OpenCore's prior benchmark are recorded in `toolchain-lock.json`. Verify downloaded archives against these pins before extraction. Example official NDK URL: https://dl.google.com/android/repository/android-ndk-r27c-linux.zip (664MB); not downloaded in this experiment. Set paths to the verified/extracted tools:

```sh
export RUSTC=/path/to/rustc
export NDK=/path/to/android-ndk-r27c
python3 prepare.py --fetch --source-dir inputs --out-dir prep
# Offline: instead put the six exact UTF-8 files expected by prepare.py in inputs/.
./build.sh host inputs build-host
build-host/padding-bench-host --quick > host-report.json
python3 validate.py --host host-report.json
./build.sh android-object inputs build-obj
./build.sh android inputs build-android
```

Android build targets AArch64 API 29+; explicit PIE and 16KiB page-size link args. `check_elf.py` rejects incorrect architecture, interpreter, non-PIE, W+X or sub-16KiB/unaligned PT_LOAD; rerun on built binary if needed. Android object compilation alone neither links the bionic libraries nor proves loader/device success.

### Run after Android binary is available

No modification to local or user phone done by Dot. On the tester's machine, with USB debugging enabled on their own ARM64 phone and authorized ADB connection:

```sh
adb push build-android/padding-bench-android-arm64 /data/local/tmp/opencore-padding-bench
adb shell chmod 700 /data/local/tmp/opencore-padding-bench
adb shell /data/local/tmp/opencore-padding-bench --quick > android-report.json
python3 validate.py android-report.json
# For longer controls:
adb shell /data/local/tmp/opencore-padding-bench --full > android-full.json
python3 validate.py android-full.json
```

CLI emits one JSON line only after exhaustive independent parity passes (7,680 cases, 61,440,000 cells/version). Report verifies 12 stable workload-specific digests over every mask/height in each schedule, input provenance, architecture, 6/12 alternating AB/BA samples and strictly positive thread CPU duration. Timed work is fills only; fixture generation, oracle and digest calculations are excluded. Quick 192 fills/batch, full 1024 fills/batch. Family 4 mixed storage, 0 uniform, 3 global; loaded control, synthetic 75%-loaded schedule, isolated, one-west-missing. No phone telemetry identifiers, permissions, reporting endpoint, thermal status, or actual gameplay. Let phone cool; run on same battery/settings, keep it idle, repeat full test. Report is isolated section-padding CPU, not whole-engine FPS, memory, heat, energy, or performance vs FCL.

### Checked in Dot cloud

`host-quick.json` is a genuine Linux x86_64 result, marked host, validated with `--host`; Android validator refuses it. Full AArch64 Android object cross-compilation passed. Actual Android ARM64 PIE cross-link and ELF load-segment structural check now passed (see android-build.txt and android-elf.txt). Phone execution remains a gate. ZIP includes relevant upstream, Rust standard library and NDK notices. Validation checks schema/consistency, not report origin authentication. CLI requires neither root nor launching the game; no credential or protected asset included.
