# OpenCore Renderer Bench 0.1.0 (Android ARM64 offline probe)

Independent application `io.opencore.rendererbench`, API 29+, target 35.
It is **not the game**, not an update to the old Adaptive Bench 0.2 APK,
and does not use update services, R2, Workers, telemetry, game assets,
network permissions, storage permissions, or an external executable.
The benchmark uses synthetic inputs and exact source excerpts from the
pinned historical Starling MIT tree; no whole-engine FPS, GPU, PSS, power,
thermal efficiency or mod-compatibility conclusion is implied.

## User workflow

Install the independent test package, select Padding or Sides and tap Quick
or Full. Keep the screen in the foreground. Use the manual JSON save picker,
copy or share action to return the report; larger reports may only be
saved. A backgrounded run is marked invalid, and no automatic upload occurs.
A device thermal status is a diagnostic signal, not a power measurement.
One suite per report, one synchronous JNI call on a single background worker.
Padding uses legacy 192/1,024 fills per batch and 6/12 AB/BA pairs, Sides
quick 16 cycles ×6 (32,000 queries); Sides full 256 ×24. Prior CLI 32×6
remains supported as a separate report profile, not this application's Quick.

## Build from source with the pinned tooling

Use `../phone-bench/tools/provision-linux.py` and `toolchain-lock.json`
to obtain SHA-256 verified Rust 1.97.0, NDK r27c, Android SDK/build tools
35 and host JDK. See [native source provenance](native/PROVENANCE.md).
The supplied extracted modules allow an offline build after tooling setup;
the full upstream source tree and game assets are not included.

```sh
export TOOLS=/path/to/verified/tools
export RUSTC="$TOOLS/rust/bin/rustc"
export NDK="$TOOLS/sdk/ndk"
native/build.sh host /tmp/renderer-host
native/build.sh android /tmp/renderer-native
# Provide a private disposable test key and password through environment.
# Do not commit them. Existing old bench keys are not used.
export KEYSTORE=/private/path/renderer-test.p12
# Set BENCH_KS_PASS securely in your environment.
export NATIVE_SO=/tmp/renderer-native/librendererbench.so
./package.sh
```

The package is separately test-signed; do not assume future cloud sessions
can reproduce this signing key or perform an in-place update. No key or
binary APK is committed here.

## Verification and limitations

APK as delivered privately: `OpenCoreRendererBench-0.1.0-arm64.apk`,
471,820 bytes, SHA256
`93293b12d5d301e4b56827fe8eaecb3dbcfacf659e025afec79b0dec566f4f7d`.
Android manifest declares zero permissions and one launcher activity,
one ARM64 native JNI library, one DEX, only licensing text assets.
v3 signature verified (v2 separately verified), APK's uncompressed native
ZIP data at offset 16,384, four ELF PT_LOAD align 0x4000, nonexec stack,
Android libc/libm/libdl/liblog only, sole exported JNI method.
Shared library SHA256
`437b3b4bc50acfa4bc311e018112354c331a8b03c3c8d5fd2ad4c68af4fd6859`.

Cloud x86_64 actual native runs for both quick/full profiles passed the
original independent CLI oracles and fixture digests (72 + 144 padding
paired records, 42 +168 sides triple records); host raw reports in
`verification/` deliberately retain target_os=linux, x86_64.
These are not real Android results. The independent Java object-tree
validation harness (not Android ART/UI) checked valid quick/full references
and rejected corrupted reports. See `qa/`, `review/` and `report-qa/`.
Physical phone install, UI interaction and timing remain unverified.
Run desktop validator on a returned report, not on host fixture as if it
were a phone:

```sh
python3 report-qa/validate_report.py /path/to/phone-report.json
```

Only reports with validated deterministic fields and no foreground
interruption are eligible; nonzero/unknown thermal state is identified for
diagnostics rather than treated as comparable cool-device performance.

Final independent checks: actual production Rust host archive through production
C JNI to HotSpot -Xcheck:jni passed both quick profiles; 4 actual host reports
accepted by Java validation/finalization logic and 86 invalid mutations rejected,
including interrupted status removal of timings. Another independent review
accepted 4 and rejected 58 fixture mutations. Neither runs Android ART/GUI.
Desktop validator and legacy Sides 16/32/full reference checks included.
