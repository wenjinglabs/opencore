# NMOD1 read-only native inspector (local opt-in)

The existing single `libvoxelpreview.so` now exposes declarative NMOD1
metadata inspection only. It directly imports the reviewed
`../../native-mod-manifest/manifest.rs` source (path from native module is
`../../native-mod-manifest/manifest.rs`), with its original registry-v2,
registry-v1 and SHA-256 code. No copied parser/registry, new DSO, foreign
execution, asset, Java/JAR load, install, dependency fetching, VXL world,
typed viewer, or live inventory mutation. The separate typed-v1 and
manifest-v2 Rust type families remain distinct, sharing the same v1 source
file; the linker may emit separate reachable implementations. The format
and assembly rules are unchanged.

Exactly one manually selected 1..65,536-byte ASCII document. JNI checks the
length before allocation/copy, copies at most that many bytes to temporary
native memory, frees it before creating the output array; no pointer from
Java retained. On parser failure or malformed input return fixed error
record. The temporary assembled Pack and registry drop before return. Only
the metadata report is returned; no retained handles, background task, global
registry mutation or cache. Bounds limit logical input and report, not total
allocator overhead, process RSS or OOM recoverability. The same ordinary
Rust library accepts declarations only, not executable mods.

## Stable NMI1 byte report

Binary little-endian report, exactly 94..863 bytes.

| Offset | Width | Field |
|---:|---:|---|
| 0 | 4 | ASCII `NMI1` |
| 4 | 2 | u16 stable status |
| 6 | 2 | registry version = 2 |
| 8 | 2 | builtin state count = 115 |
| 10 | 2 | declared extension states ≤4096 |
| 12 | 2 | items ≤1024 |
| 14 | 2 | recipes ≤1024 |
| 16 | 2 | assembled package count = 1 on success |
| 18 | 2 | reserved = 0 |
| 20 | 32 | registry fingerprint raw SHA-256 |
| 52 | 32 | pack fingerprint raw SHA-256 |
| 84 | variable | exactly five u16 length-prefixed ASCII fields, no trailing data |

Fields in order: canonical package namespace (≤48), version (≤17),
lexically first declared extension state canonical (≤512; tabs separate
properties), lexically first item name (≤96), lexically first recipe name
(≤96). A category with zero declarations has empty sample. Registry builtins
are **not** declared extension states. Both fingerprints are identity only,
not signatures, security authorization or evidence of game compatibility.

Failure: status nonzero, registry version and builtin count still present;
extensions/items/recipes/package count/reserved, both hashes and all five
field lengths zero. No raw parser strings, file paths or arbitrary error text.

| Code | Meaning | Code | Meaning |
|---:|---|---:|---|
| 0 | success | 15 | dependency version mismatch |
| 1 | empty/null/oversize input | 16 | dependency cycle |
| 2 | non-ASCII input | 17 | duplicate block |
| 3 | parser limit | 18 | duplicate state |
| 4 | header | 19 | unknown block |
| 5 | name | 20 | missing block state |
| 6 | namespace | 21 | duplicate item |
| 7 | version | 22 | unknown item |
| 8 | malformed | 23 | duplicate recipe |
| 9 | number | 24 | recipe multiset conflict |
| 10 | unsupported record | 25 | recipe cycle |
| 11 | unsupported behavior | 26 | count/stack limit |
| 12 | duplicate package | 27 | undeclared dependency |
| 13 | duplicate dependency | 28 | pack identity mismatch |
| 14 | missing dependency | 29 | registry validation |
| 30 | internal/allocation/exception | | |

Single-package scope intentionally rejects missing dependency instead of
resolving/installing it. Some multi-package statuses cannot appear in this
single-package API but are mapped explicitly from every frozen error variant.

JNI entry `io.opencore.voxelpreview.NativeModInspector.nativeInspectNativeMod(byte[])`
returns a byte array. Private Rust C bridge accepts fixed 863-byte output
buffer, does not expose a transfer handle or C ABI in the dynamic symbol
table. A pending JVM exception returns null, not a fabricated success.

## Evidence and reproducibility

Original pinned `native-demo.nmod` produces 194 bytes, two extension states,
two item declarations, one recipe, exact canonical names and hashes:

- registry SHA-256 a63d3734c68f4c134175b3fc3809c35680bdf01b559a274183f15a76d99fedfd
- pack SHA-256 09d92d4377e8432e875427b10da6f8d7948c867cddf69422a4fc772b137a5c27

Build/test existing actual host JNI harness:

```sh
RUSTC=/path/to/rustc NDK=/path/to/ndk JAVAC=/path/to/javac \
  ../typed-inspector-qa/run-host.sh /tmp/nmod-jni
```

24 Rust unit tests (old engine/typed-inspector, new inspector and existing
registry/SHA tests), old typed inspector Java/JNI and actual EGL viewer
regression gates pass. Added JDK `-Xcheck:jni` tests exercise the real original
sample, exact valid 65,536 bytes/600 items, 65,537 byte and 2 MiB rejection,
empty package, canonical record reorder, changed recipe changes pack but not
registry hash, 512 four-thread independent valid+missing dependency calls,
unsupported script/behavior, malformed/namespace/version, duplicate/cycle,
ZIP/JAR-like header and missing dependency. Old VXL save bytes unchanged;
old live load rejects NMOD1. Host tests do not claim physical phone runtime.

Official Rust1.97.0/NDK r27c API29 ARM64 stripped native library
518,368 B versus 0.9 386,760 B (+131,608 B / +34.03%, about 128.5 KiB).
Four 16KiB-aligned PT_LOAD segments; thirteen JNI exports only, same six
system DSO dependencies. This is size, not measured process RSS or FPS.
No performance effect on live game claimed.
