# Typed core API 0.1.0 — isolated Rust/C integration boundary

**Not a second gameplay engine or a default APK path.** This is one reusable
library which links our existing typed registry, SparseWorld, SectionView and
typed-section-mesh source modules. No copy of their implementation and no
alternate renderer, JVM, game assets, mod loader, network or input system.
No raw Minecraft saved-world content or built binaries are in this repository.
Actual game/render integration is not complete.

## Safe Rust path (hot operations)

TypedCore owns a SparseWorld and at most one derived mesh. Create with section
and dense budgets; insert a known uniform section or import exact MCSR v1,
read/modify resident cells, export MCSR or logical MCSW snapshot, restore
snapshot into a freshly validated world, explicitly compact a uniform section.
Unknown coordinates/sections remain errors or None, not Air. All 72 registry
IDs are retained exactly in typed storage, invalid IDs never truncated or
converted. The mesh is limited to the supported full-cube subset in its own
README; unsupported typed shapes fail with exact byte and local coordinate.
Identity/state storage does NOT imply implementation of that block's behavior.

For in-process rendering/simulation use safe Rust section_view /
section_neighborhood and mesh_quads / mesh_deferred immutable borrows.
One section lookup or descriptor slice borrow rather than crossing FFI per
cell or quad. Borrow lifetimes block core mutation while used.
Build modes Unit (reference) and Greedy (experimental) are **explicit**; no
automated policy or production default. Unknown neighbor deferred bit masks
remain separate from actual emitted quad bytes.

Mesh results invalidate after successful logical edit/insert/import/restore.
No-op edits, failed logical mutations, and semantic-preserving compaction
keep a valid result. Any new build attempt drops previous geometry before
validation: invalid mode, missing/unsupported input or transfer-busy build
leaves no mesh. Successful snapshot restore swaps to the new validated world,
resets its process-local semantic revision to 1 as specified by SparseWorld,
and drops derived output; failed load keeps the old world. Thus tc_revision
is not a monotonic handle-lifetime cache key (also wraps at u64 max).
Read-only views must be reacquired.

## C ABI v1: bounded control/bulk data transfer, not a hot path

See typed_core.h for exact version, status codes 0..27, structs and symbols.
C layout verified: Reply 16 B, InputChunk/OutputChunk 72 B, MeshReply 32 B,
MemoryReply 48 B. Platform compiler handles by-value ABI.

**No exported function accepts a foreign pointer.** Only scalar integer
opaque handles and fixed-size by-value chunks. Therefore there is no attempt
to guess pointer validity, aliasing or foreign buffer lifetime; a C/JNI shim
can copy between its own validated buffer and these calls. Call with the
matching header and platform C ABI. An arbitrary malicious caller violating
the declared calling convention is outside what any C library can guarantee.

- Maximum 4 concurrent handles; monotonic positive u64 IDs never reused
  (checked increment, zero/stale rejected), explicit tc_free releases world,
  mesh and any staged transfer. Full table rejects creation. Per-core resident
  section cap 4,096 and configured dense count from SparseWorld. A single
  global synchronized table serializes calls; lock released before returning
  each call, never held while waiting for caller input/chunks. Same-handle
  multistep transfer sequences must be coordinated by caller; no parallel hot
  world engine promised. Heavy individual snapshot/mesh calls may serialize
  other clients. Panic catch prevents unwind across ABI (poisoned lock fails
  closed); cannot promise OS/allocator OOM recovery.
- One staged buffer slot per handle: Idle, Upload, Download. Global staged
  retained Vec capacity cap 32 MiB; checked before reservation (upper bound
  for snapshot output, exact MCSR length), actual allocated capacity rechecked
  before retention. Per-handle upload length bounded by configured section
  budget (MCSR exactly 4,120 B; MCSW snapshot at most 16+4,109*limit B).
  A second transfer returns Busy. Reads allowed while staged; world mutation
  or another build rejected Busy (build also invalidates earlier derived
  mesh). Explicit tc_clear_transfer discards staging/download only.
- Begin upload kind 1 MCSR or 2 MCSW. Each by-value chunk has len 1..64,
  reserved=0, appended sequentially, ignored bytes beyond len. Check total
  length, no gaps or overruns. Incomplete finish leaves transfer to resume.
  Completed upload consumed even if invalid, world kept unchanged on error.
- Prepare export/snapshot returns exact byte length if retained. Read offset
  up to 64 bytes, zero-padded output; offset==length EOF/len0; larger offset
  Range. Clear explicitly. Downloads cannot silently change with later edits
  because mutation requires Idle.
- MeshReply returns exact known quad count, unknown deferred face count;
  Unsupported has state and center-local coordinates (incl one-face halo).
  UINT32_MAX for absent detail. Read single 8-byte descriptor as little-endian
  u64, or 8 descriptors / 64-byte chunk by first quad index. At count = EOF,
  above count fails. Deferred rows face order +X,-X,+Y,-Y,+Z,-Z, u16 bits
  x-fastest in the mesh's plane axes. Query result Missing vs OK/Air distinct.
  No hidden mesh/stale handle fallback.

The 32 MiB limit is **retained transfer buffer capacity**, not full process
RSS: caller output, source snapshot, old/new worlds during atomic replacement,
MCSR validation temporary, mesh Vec, metadata allocation/stack and allocator
overhead are separate. A rejected allocation may leave a reserved metadata
capacity larger than before without changing semantic cells/revision.
Four maximum dense worlds alone have up to 64 MiB cell payload. MemoryReply describes the selected world's resident backing
only (not mesh/staged/process). tc_staged_bytes / tc_total_staged_bytes
describe retained transfer capacity. A snapshot may conservatively reject
when its representation upper bound exceeds remaining staging budget even if
canonical uniform compression would produce smaller output. No eviction,
silent data loss or promised RSS hard limit.

## Validation and built library

6 Rust tests passed (3 core/FFI lifecycle suites + 3 registry tests). Scope:
exact typed MCSR/snapshot byte roundtrip, unsupported mesh errors, unknown
vs air, stale mesh invalidation, bad coordinates/IDs, failed edit/import
world unchanged, malformed sidecar/snapshot, pending transfer guards,
incomplete/overrun/reserved chunk refusal, zeroed tail/EOF/out-of-range,
independent handle close, 4-handle cap, global 32 MiB staging rejection and
capacity reclaimed after free. Actual host C compiled with -Wall -Wextra
-Werror, shared-link and real by-value roundtrip executable passed. AArch64
NDK r27c API29 actual staticlib and stripped shared object produced. All
PT_LOAD segments align 0x4000, 24 tc_* exported symbols, libdl/libc only.
Android library statically links Rust std; distribute required notices with
artifact. ARM build is ABI validation only; not Android execution.

Independent reviewer used a real C caller of the shared library: 11,086
assertions plus 480,000 multithreaded calls passed, including exact ABI
offsets/by-value chunks, monotonic/stale handles and limit, cross-handle staging
capacity/free, independent MCSW CRC and 8,192 cells, failed upload rollback
and consumption, Busy/unsupported mesh invalidation, zero-tail EOF and MCSR
parity. No blocker found.

Build/test reproducibly (preinstalled verified compiler/NDK; no downloads):

    RUSTC=/absolute/path/to/rustc CPU=4 ./build.sh host /tmp/typed-core-host
    RUSTC=/absolute/path/to/rustc NDK_CLANG=/absolute/path/to/aarch64-linux-android29-clang ./build.sh android /tmp/typed-core-arm64
    python3 summarize.py host-transfer.csv

Cargo manifest and lockfile are also provided, zero external crates. Offline
cargo test --release passed (same six tests; no doctests), with the verified
RUSTC and RUSTDOC binaries. It intentionally references sibling source modules
from the existing repository tree. Android
C test cross-linked via the same ABI header, not executed on desktop.

## Control ABI cost experiment (host-transfer.csv)

Rust 1.97.0 opt-level=3 codegen-units=1, Linux x86_64 Intel Xeon Platinum
8573C CPU4, 18 alternating AB/BA groups per case. Synthetic inputs, exact
output/digest parity all. Direct A = safe Rust; B = extern C API invoked from
Rust on same host, real by-value ABI function boundaries, not JNI/IPC or
device measurement. Includes creation/free, whole binary import/restore and
export, digest and output-copy. Mesh descriptor read is prebuilt, direct
borrow vs staged 8-quad chunk calls; build excluded. CPU and wall logged.

| Case | Bytes/repetition | Repetitions | A CPU median ms | B CPU median ms | Median paired B/A |
| --- | ---: | ---: | ---: | ---: | ---: |
| MCSR roundtrip | 4120 | 128 | 7.517 | 8.396 | +12.1% |
| 128-section snapshot | 132848 | 16 | 34.738 | 38.555 | +16.9% |
| Unit-mesh descriptor read | 12288 | 128 | 2.124 | 2.270 | -1.9% |

Positive = slower; cloud noise and digest/CRC costs dominate portions of
the measurement. MCSR 130 data block calls per roundtrip, snapshot 4,152,
mesh descriptor read 192 per scan. Actual sampled upload capacities 4,120
and 132,848 B. No claim of descriptor read acceleration (11/18 wins only)
or hot-path suitability; JNI overhead not included. Prefer safe Rust borrow
for hot loops. No APK change or on-device usage/thermal/FPS claim.

Independent external caller source: `independent_c.c`. Compile against
the actual host cdylib/header with C11, `-O2 -Wall -Wextra -Werror -pthread`.
Root reran the independent ABI, bounds, state, stage, rollback and concurrent
tests (11,086 checks and 480,000 multithreaded direct calls).
