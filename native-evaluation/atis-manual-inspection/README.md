# Manual read-only ATIS backup inspection (host-only)

**Current format clarification:** the existing exchange format is **ATIS
wire version 1**, with the fixed builtin **state registry version 2** (115
exact storage identities). There is no ATIS wire version 2 in this source;
unknown wire versions and different registry fingerprints are refused. It
is not a Minecraft world/region file, MCSR, MCS2, VXL1, NWP2, SWD2, a playable
world or modpack. No rendering, gameplay behavior, assets, Java mods,
storage migration, save writes, installation, automatic scans or upload.

The production Android typed inspector currently accepts only **MCSR v1**,
exactly 4120 bytes, 72 states, fixed 92-word native report with optional
checked mesh preview. It is **not** a safe ATIS entry. Existing typed core
C export accepts MCSR/MCSW only; current APK has no ATIS JNI declaration or
equivalent complete strict Java decoder. Existing Android
`WorldBackup.boundedRead` also has 64KiB hard scope, much smaller than
ATIS's format ceiling. Do not pass ATIS to MCSR, enlarge that shared limit,
coerce unknown states into existing gameplay IDs, or pretend the
experimental Rust decoder is already available from app Java. Therefore
this authorized milestone is an isolated Linux x86_64 host source-only
manual inspection tool, not an Android screen. No changes to current
LauncherActivity/menu, VoxelApplication worker, UI permissions/manifest,
native library/ABI, any original/typed/finite world or existing backup
flow. Exact existing reviewed surface source hashes are recorded in
`results/existing-surface.sha256` (not build dependencies). Existing
strict native codec/registry and test source dependencies pinned in
`dependencies.sha256`.

## Explicit local selected file and bounded immutable result

Uses the existing **authoritative** `anvil_typed_import::codec::decode`
from the checked read-only Anvil typed import crate; no alternate
parser/data format or external network. Accepts one caller-supplied
closed file. No scanning a parent folder, opening a .mca, writing
anything, exporting a modified section, constructing a live scene or
retaining a native/world handle. Existing decoder validates exact
header, wire version, flags, builtin fingerprint, full signed aligned
origin extent, length, CRC32/ISO-HDLC, strict canonical local palette,
property strings/order/uniqueness, recomputed optional mapping claims
and all4096 local packed indices before allocating an owned state
representation. Lean/claimed profiles produce identical semantic
classification; a claim never grants storage support.

The host CLI requires a single exact path and optional `--checksum`.
Linux x86_64 only: final component lstat regular and size cap,
read-only O_NOFOLLOW/O_NONBLOCK open, fstat identity/size/type/time/mode
match, fallible exact-sized buffer, exact-length read and one extra
byte probe to reject growth, fstat plus lstat recheck after reading.
No symlink final component, FIFO, directory, device, partial prefix or
oversized input is accepted. Not an authenticated openat directory
traversal or a guaranteed atomic read against hostile live filesystem
changes: parent path components may be symlinks, require explicitly
selected closed regular backup. No bounded-return promise on a hung
filesystem. No app network code; does not prove an underlying mounted
filesystem/provider never uses network. Errors are fixed labels,
no selected path, raw bytes, identities or property values. Invalid
file exits nonzero with no stdout report.

Format hard cap **8,419,396 B**; input allocation checked with
`try_reserve_exact` and observed logical input Vec capacity bounded
by cap, no second unbounded read. Decode can separately own canonical
arena ≤8MiB + bounded descriptors/indices. Aggregation is one
4096-element u16 stack histogram (8192B), one pass over actual
indices then one pass over distinct local identities; no per-cell
allocation, no retention of content after returning aggregate.
Input and decoded backing can coexist while parsing (not a single
cap on all process memory); allocator, fixed builtin lookup table,
stack and OS overhead separate. No claimed peak RSS or power.

Report and counts are owned immutable scalar values with private
fields and read-only getters. No section names, coordinates, IDs or
property text in the default JSON/Debug. `mapped_storage` means
exact match to a declared fixed builtin storage identity **only**,
not implemented gameplay, shape, renderer or mod compatibility.
`unsupported_storage` preserves exact unmapped identity while
decoding, never translated to air/default/placeholder. Nothing is
made playable. For each category:
- `entries` counts distinct canonical **local palette** identities,
  including unused; `used_entries`/ `unused_entries` distinguish actual
  cell usage.
- `cells` counts actual saved occurrences, exactly4096 across both;
  entries and cells independently cross-checked against original
  decoder's coverage.
- Property-bearing palette/used entry and actual cell counts;
  palette property pairs count number of key+value pairs once per
  canonical local identity (includes unused); weighted cell property
  pairs count its occurrences across all actual cells. Empty-valued
  printable fields still count as a pair when validated. A property
  does not imply gameplay support. No names/values printed.
- Default checksum **omitted**. Explicit local-only `--checksum` adds
  the verified semantic section SHA-256 from existing decoder, includes
  signed origin, canonical sorted identities including unused, and
  packed indices but not optional claims. It is an identity/comparison
  checksum, not proof of authenticity or a signature. Do not attach
  actual checksum to feedback, diagnostics uploads or logs. No report
  contains coordinates or identity text. File byte length and presence
  of claims are aggregate envelope metadata.

Example command (caller chooses its own file explicitly):
```sh
atis-manual-inspection /chosen/section.atis
atis-manual-inspection --checksum /chosen/section.atis  # local comparison only
```
Correctly validated unknown-only sections are successful **inspection**
reports with all cells explicitly unsupported, never a playable import.
Any invalid version/CRC/property/claim/index/length fails closed, no
partially parsed success.

## Actual verification

- Rust host file guard test: exact regular closed file; growth,
  truncation, same-length edit, path replacement/removal after opening,
  symlink/directory/oversized refused. Normal unopened FIFO and missing
  file also tested in Python. Exact selected regular file unchanged.
  `cargo test --offline --locked --lib --bins` passes; rustdoc-only
  tooling not available in locked toolchain, no doctest claim.
- Independent authored Python **38 valid reports, 48 hostile refusals**:
  all115 exact builtin states, unknown/mod/known-name-with-wrong
  properties, delimiter/empty value, used/unused identities,
  all local widths0..12, exact max frame8,419,396 bytes, one byte
  beyond refused, both lean/claims and semantic checksums,
  changed valid origin distinct checksum, wrong CRC, repaired CRC
  header/registry/version/flags/origin/count/order/claim/index/key/
  property errors, truncated/trailing bytes, duplicate/unsorted keys,
  symlink/FIFO/dir/missing/oversized sparse, invalid UTF-8 filename.
  Independent existing Python frame/registry oracle fully calculates
  all expected counts and semantic SHA; strict JSON types/values
  compared; all invalid results no aggregate and no path/raw detail.
- Previously authorized actual **closed official 1.21.8 supported
  marker** fixture already passed clean original first+restart boot
  and exact persisted marker tests. No new server, network, download
  or source world write. Existing native codec validates and creates
  lean/claims in-memory roundtrips of one prior selected chunk record;
  only the prior marker section's two frames are staged in private
  temporary file then explicitly inspected,
  exact all4096 canonical cells in both profiles against both existing
  independent NBT parsers, exact prior marker distribution. **4096
  storage-mapped, 0 unsupported, three distinct used mapped identities,
  0 property-bearing cells** in both profiles. Local optional checksum
  privately verified against independent oracle, never reported;
  default report omitted it. Selected NBT bytes/region identity,
  size/mtime/ctime and temporary frame bytes unchanged. Aggregate-only
  `results/actual-marker.json`; no raw world, frame, coordinates,
  actual identity/fingerprint or private path in repository.
- Host release build with locked Rust1.97 and exact offline path
  dependencies. No Android SDK/NDK/JNI build or new exports needed
  because this is host-only. No physical device or actual app UX claim.

## Future Android manual inspection boundary (design only, blocked)

Do not modify current MCSR button/preview or route through its native
function. A separate clearly labelled user action **检查 ATIS 备份
（只读 · 登记表 v2）** would use explicit ACTION_OPEN_DOCUMENT,
CATEGORY_OPENABLE, no broad storage permission, write/persist URI grant,
background scan or file picker auto-opening. Provider may sync.
No path/filename/coordinates/identity fields displayed in shared
feedback. Use an exact one-use instance/visit-bound picker ticket,
reject stale/unmatched results, do not replay after recreation, no
in-progress backlogs. Read only user-selected content on existing
application's bounded isolated worker (share a budget/single flight with
MCSR/native inspectors), never UI thread or game renderer. Stream may
have unknown size, zero progress, cancellation or provider exception;
read max policy+1 with fallible bounded backing, reject oversize or
invalid/partial without preview. Do not expand `WorldBackup` shared
VXL/MCSR cap. For low memory Android can choose smaller **explicitly
labeled** inspection cap, not silently accept truncated frame; true
memory cap needs account for Java byte[], any JNI copy, Rust decode
arena and descriptors concurrently. Never release worker budget just
because a UI timeout/revoke occurs; wait actual read/decoder completion.
On exact current visit/foreground, display numbers and storage-only
disclaimer in local read-only dialog. No play/preview/world slot
mutation/handoff, no automatic checksum to feedback; optional local
checksum on explicit separate action. Failure fixed status, leave
current menu/world untouched.

This design requires separate approval before adding a narrowly scoped
JNI bulk byte-in/aggregate-out entry backed by existing Rust decoder
(or a fully independently reviewed exact equivalent managed decoder).
A new ABI would require exact export/format/cap/ownership gates,
actual JDK JNI, source closure/SDK/D8/ARM64 API29 and hostile/lifecycle
tests, then device validation. Existing MCSR/MCSW and original engine
ABI do not meet this format safely now. This study intentionally
does **not** implement a speculative Android route or pretend the
host CLI is available in APK.

## Reproduction

Run from this directory with locked Rust/Cargo and fresh scratch target
outside checkout; no network. The prior official marker audit is
optional and must be explicitly supplied the already authorized
closed fixture and prior verified successful report; no discovery.

```sh
export RUSTC=/path/to/rustc CARGO=/path/to/cargo
mkdir empty-results
bash run.sh absent-stage empty-results
# If separately authorized exact closed marker and report available:
bash run.sh another-absent-stage another-empty-results /closed/smoke-world /private/prior-marker-report.json
```

Runner verifies dependency pins, builds/test host under separate target
dir and emits aggregate evidence. Only small source/log artifacts in
repository. Exact source/result hashes: `sha256sum -c results/SHA256SUMS`.
