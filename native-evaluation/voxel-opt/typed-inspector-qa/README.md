# Integrated read-only typed MCSR inspector

This is an internal **direct Rust library** of the existing single
voxelpreview engine, not a second gameplay engine, not a separate dynamic
library, and not an import into the live VXL world. Native code already
used by typed-core-api commit 9426376 is shared via path modules in
`native/typed_core_safe.rs`, compiled as one Rust rlib and linked into
the current staticlib through --extern. The standalone tc_* FFI/handle/
staged-transfer module is intentionally not compiled. No algorithm or
typed registry implementation was copied or changed.

JNI: `io.opencore.voxelpreview.TypedSectionInspector.nativeInspectTypedSection(byte[]) -> int[92]`
in the existing `voxelpreview` library. No GL context needed. Caller uses a
background worker after explicit file selection. Exact MCSR v1 only: 4,120
bytes; exact header/reserved/version/registry bytes, checksum, aligned
bounded origin, 4,096 checked typed state IDs. It does not accept MCSW
snapshots, VXL saves, ZIPs, game assets, or arbitrary paths. Nothing
is persisted or sent to a service.

JNI checks Java input length before copying; only a valid length copies
into a fixed 4,120-byte stack buffer, so a large/malformed input cannot
size an allocation. Rust creates one ephemeral TypedCore with section/dense
budgets 1/1, invokes the canonical loader, borrows its section view directly
to count exact state IDs, and builds the reference **Unit** mesh via the
existing typed-core API. Unknown neighbors all remain absent/unknown:
report exact deferred boundary faces separately, not implicit air.
When a state is not in the supported full-cube mesh subset, surface its
precise unsupported code/location and keep mesh counts unavailable. No
opaque approximation or automatic live game-world replacement.
The inspector never accesses the gameplay STATE mutex, renderer, storage
or VXL output. The ephemeral section, mesh backing and native output
are released on return. Panic catch prevents unwind across C. Resource
sizes are bounded but catastrophic allocator/JVM OOM still cannot be
guaranteed recoverable. A pending JVM allocation/copy exception is left
to the JVM rather than converted into misleading success.

## Report v1: exactly 92 signed 32-bit integers

| Index | Meaning |
|---|---|
| 0 | report schema = 1 |
| 1 | import Status code (0 success) |
| 2 | mesh Status code (-1 not attempted, 0 success, 16 unsupported) |
| 3…5 | origin x/y/z, multiples of 16 in ±30,000,000 |
| 6 | typed registry version = 1 |
| 7 | registry state count = 72 |
| 8 | cells = 4096 for valid imported section |
| 9 | distinct exact typed state IDs |
| 10 | total air cells (air/cave_air/void_air IDs 0–2) |
| 11 | non-air cells; not a claim of collision solidity |
| 12 | dense storage flag 0 uniform / 1 dense |
| 13 | logical dense payload backing bytes (0 / 4096), not RSS |
| 14 | known reference UNIT quads (unit faces), only if mesh status 0 |
| 15 | deferred unknown-boundary unit faces, only if mesh status 0 |
| 16 | unsupported raw state ID, only if mesh status 16 |
| 17…19 | center-local unsupported x/y/z, only if mesh status 16 |
| 20…91 | histogram of exact IDs 0…71, counts sum 4096 |

Invalid import: only indexes 0,1,2,6,7 are populated (schema, status,
not attempted -1, registry, registry state count); every other index is -1.
Valid import means complete metadata/histogram. If mesh unsupported, 14/15
are -1, never zero pretending empty, and 16…19 give the rejected state and
location. If mesh succeeds, 16…19 are -1. An unexpected other mesh failure
also yields unavailable mesh counts/location while preserving import metadata.
Status meanings are identical to typed-core-api/typed_core.h (import length9,
header10, checksum11, invalid state13, origin3). A null JNI return is reserved
for JVM allocation/copy failure. No arbitrary input text echoed.

## Verification

```sh
export RUSTC=/verified/rustc NDK=/verified/android-ndk-r27c
JAVAC=/verified/javac ./run-host.sh /tmp/typed-inspect-host
../native/build.sh /tmp/typed-inspect-arm
```

The host script compiles the same safe-core rlib once and links it both into
existing engine unit tests and into a real JNI library. 17 unit tests
passed, including exact loader rejection, reference exposure/deferred,
unsupported state/location and FFI capacity/invalid-pointer-argument gate.
JDK -Xcheck:jni tests run synthetic fixtures only: all 72 uniform and
single-cell typed states, exact histogram and independent known/deferred
face oracle, extreme aligned positions, checkerboard worst-case count,
unsupported lever location, null/short/long/large array rejection, header/
registry/reserved/checksum/state/origin errors, four concurrent inspector
callers, byte-identical unchanged VXL live save across all inspector calls,
old VXL load roundtrip and MCSR rejection by old VXL load. Samples and
test results in host-jni.txt. No real device run.

Actual ARM64 JNI DSO cross-linked via NDK r27c, API29, all four PT_LOAD 16KiB.
Seven prior MainActivity exports plus exactly one dedicated inspector
export; no tc_* dynamic exports. Stripped DSO increased 18,032 bytes (+5.02%),
see size-report.txt and android-elf.txt. Real memory/time/phone behavior
not claimed; logical section payload is not total app memory.

Independent actual JNI oracle sources under `independent-java/`. After
`run-host.sh OUTDIR`, compile those separate classes to a fresh class path
and execute:
`java -Xcheck:jni -cp INDEPENDENT_CLASSES io.opencore.voxelpreview.TypedSectionInspector /absolute/path/to/OUTDIR/libvoxelpreview.so`.
Root reran 481,494 assertions across exact state histograms, mesh/deferred
counts, corrupt IDs, parallel inspection, and unchanged old game save bytes.
