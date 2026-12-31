# Original finite inventory + typed world pair (NWP1 gate)

Host/source prototype only, **not integrated** into engine, APK, user
saves, world selection, renderer, player, inventory UI or existing durable
Store. The original VXL1/slot0 and VXS2/NMIN codecs remain unchanged. The
single existing native engine is the eventual consumer; this is neither a
new gameplay implementation nor Minecraft mod parity claim.

## Exact placement transaction

Reuse the actual NMOD manifest Pack type (re-export of slots::manifest),
actual native-mod-crafting Inventory/NMIN codec and actual
PlayableTypedWorld/Catalog/VXS2 codec; no parallel duplicate ID vocabulary.
Session is one privately owned world, one finite pack-scoped inventory and
one checked persistent u64 generation. Explicit new assignment starts
generation1; load restores it; revision fields inside each object are still
process-local and restart at1. NMIN does not itself encode previous world
slot ownership, so pairing existing independently validated data is an
explicit caller assignment, never an implicit cross-slot transfer.

`Session::place(pack,bound_item,x,y,z)` checks exact pack identity,
generation overflow, real coordinate and empty target, explicit Catalog
approved solid cube by exact canonical item state (plain/unapproved/foreign
items reject), then prepares cloned inventory with removal of **one** unit
in actual deterministic slot order. Stock failure leaves original world
unchanged. Remaining count checked before commit. The existing world edit
checks valid material policy, revision, and changes exactly one cell or
returns unchanged. After success only infallible local move of the prepared
inventory and incremented generation; no fallible operation, external
callback, raw setter or separate component publication. Every Result
failure preserves existing serialized bytes, both revisions, and generation.
No mutable World/Inventory reference escapes Session; read-only views only.
Successful placement consumes the last actual approved NMOD block item if
count1, leaves zero stock and one cube, never recreates a missing item.

Scope deliberately excludes removing/dropping blocks, networking, arbitrary
Minecraft shapes, Java mods, inventory sharing, player/reach/raycast/
overlap checks or game UI. Actual controller must establish placement reach
and collision safety before a future integration. Included synthetic recipe
test uses real declared two slate chunks -> one amber tile, then exactly
one placed amber, no lost/duplicated item. This is finite stock; no switch
to sandbox infinite blocks. There is no real on-device inventory yet.

## NWP1 envelope version 1

All integers little endian. One deterministic bounded buffer, not a new
VXS2 variant or NMIN variant. Header 112 B:
- bytes0..4 NWP1 magic, 4 format1, 5 typed slot1..3 (slot0 denied),
  6..8 reserved zero;
- 8..16 nonzero logical generation u64;
- 16..48 exact NMOD pack fingerprint SHA-256;
- 48..80 exact approved merged state registry fingerprint;
- 80..112 exact material policy fingerprint.

Then two records in strict order. Each 16B subheader has four-byte type
(VXS2 then NMIN), u32 declared payload length, u64 echoed same generation.
VXS2 payload exactly 49,268 existing bytes; NMIN payload exactly existing
44..300 bytes (0..64 inventory slots), no hidden payloads. Last 4B outer
CRC32/ISO-HDLC over all previous bytes. Inner checksums remain required.
Total overhead 148B, exact length 49,460..49,716 bytes.
No allocation from unbounded claimed length. Checks range and checked
addition, exact type/order/gen/length/end, outer checksum and identities,
then uses both existing inner validators. Wrong slot/pack/registry/policy,
generation zero, noncanonical framing, unknown invalid material or item,
repaired outer CRC hiding corrupted inner checksum/header/state all reject.
No silent data repair or fallback. `validate` returns bounded metadata only,
never installs a world. `load` constructs checked Inventory and World only
in local ownership, returns one Session on complete success. Reopen exact
same bytes/config gives same pair generation and exact inner state.

CRC and generation echoes detect accidental corruption/mixing of UNMODIFIED
records at different generations. This is not authentication, anti-rollback,
unique globally scoped commit identity, or proof of previous ownership.
Adversarial rewriting payloads/tags and recomputing CRCs, or independent
sessions with same slot/generation/catalog, could create a valid differently
paired envelope. Future authoritative persistence must compare **exact old
complete envelope bytes**, not just generation, under the existing locking
and private-directory trust model, and only publish a Session-owned complete
buffer. This prototype never attempts adversarial provenance guarantees.

## Simulated interruption and future publication gate

Test-only atomic in-memory publication model: keep old complete immutable
buffer, stage candidate independently, verify whole envelope, then move a
single complete buffer into committed slot. Interrupt before stage, partial
stage or after checked stage leaves old; after abstract atomic move new.
Torn equal-length prefix/suffix splices at each changed byte boundary and
256 deterministic random cut locations in both directions are either
exact old/new or rejected, and any valid load conserves remaining last
item + one placed cube exactly. Complete old-generation record substituted
in new envelope with repaired outer CRC is rejected by echoed generation.
No simulated independent writes of VXS2 and NMIN, because that would create
the very duplication/loss gap being avoided.

The existing reviewed actual file Store accepts VXS2 only. This prototype
does **not** extend its path/API or do actual file I/O, so no physical crash,
process-kill, flash, fsync or power-loss claim. Future work must publish
these complete envelopes under separate fixed private per-slot names
using vetted no-follow/lock/no-clobber/atomic rename/backup/fsync protocol,
validate envelope/slot on read, retain old bytes on uncertainty, surface
recovery status, and retire independent world/inventory writes only after
migration and failure tests. Must never overwrite original slot0 or
implicitly pair an unbound old inventory. Until then do not enable actual
finite inventory gameplay persistence.

## Bounded memory and verification

Resident typed cells 49,152 B + Inventory inline object304 B + generation8 B
and world/catalog/registry object data. No copy of dense world when placing;
one inline Inventory clone304 B plus existing removal plan256 B (560B
named temp arrays/object, small bound item and metadata additional).
A snapshot uses world bytes49,268 + inventory up to300 + envelope up to
49,716 =99,284 B concurrent named serialized buffers, in addition to
resident typed world/catalog/inventory. Original component bytes retained
only during save; future streaming writer not implemented. Old/new envelope
buffers coexist up to99,432 B in simulated model; no per-frame I/O.
Reopen temporary new world49,152 B plus inline inventory; when caller keeps
old active until validation, world buffers98,304 B and two inventories608 B
may coexist. Encoded source copies/metadata/registry allocation/allocator
rounding separate, not hard RSS or OOM guarantee. No speed/power claim.
No extra global per-world raw registry data. No protected assets or actual
saved user world data included.

Rust 1.97 optimized x86_64 host: 18 tests, 6 new combined behavior/checks
and 12 inherited original World/registry/SHA. Last-item conservation and
exact reopen, sixteen sequential placements with entire 24,576-cell
oracle, actual declared recipe output consumes one cube, full64 stack
ordering/max envelope, out-of-bounds/occupied/unapproved/foreign/plain/
insufficient/overflow failures, deliberate malformed repaired CRC framing/
type/length/generation/inner codecs, explicit corrupt/foreign identity,
in-memory old/new splice and mixed-record rejection. ARM64 Android
relocatable object crossbuild passed. No test/device install/APK edits.

Run `RUSTC=<rustc> ARM64=1 ./run.sh`.

Independent review: 629 exact conservative placements, 421 failed requests
with unchanged pair bytes and both revisions, 81 byte-identical canonical
pair reopens/sequences across all three typed slots/max64 stack ordering,
1,134 repaired-CRC invalid record/header/inner ID/count rejects; every
cell and inventory slot checked. Reviewer found no source blocker, retains
the explicit non-authentication/non-disk-durability scope.

## Subsequent finite-playable adapter

The isolated [native-finite-game](../native-finite-game/README.md) prototype
adds immutable exact-mapping PlacementToken selection and inventory-only
named recipe / deliberate destroy-no-drop transactions over this Session.
No NWP1 envelope/schema/lasting save format change. Token revalidates
live target, policy, inventory and generation/revision on use; it cannot
reserve/duplicate stock or grant an item. Prior pair tests still pass.
