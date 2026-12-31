# Source-only multi-Y original finite pack authority and NWP2

This independent experiment connects the **actual frozen SWD2** signed 3D
original Game / Owner / renderer with **actual NMOD1 Pack and Inventory**
(NMIN + named exact shapeless recipe). It does not change any live APK,
SWD1/SWD2 storage path, D224 JNI, Java UI, or prior operating world. It is
not a Minecraft/Java mod execution, official asset import, survival system,
or mobile performance measurement.

## Explicit limited policy

For an explicitly selected assembled pack, the one approved mapping is
**item** `native_demo:amber_tile` whose declared **block state** is exactly
`native_demo:amber_tile<TAB>finish=matte` in that pack's registry →
existing original material 7 in the independent original scene registry.
Both canonical declarations are checked. Neither a raw state/item ID cast,
nor an alias for the same state, unsupported block-state item, plain item,
foreign pack item or arbitrary behavior is accepted. The NMOD1 sample's
slate input is stock metadata, not an approved playable cube item.
Other declared recipes/stock have no automatic rendering/behavior.

The actual shared Game selection is set to material7 once during construction
and remains private; rejected placement/miss never performs a selection
change. The one native placement action receives a pack-bound item, checks
exact session horizon (owner, owner epoch, scene and delta revisions, pair
generation) and pending status, checks non-wrapping pair generation,
preplans one-item removal and remaining stock in a fixed inline
Inventory clone, then calls the existing action-only controller ray
(with exact body collision, boundary/unsupported barrier and owner stamp
preflight) and actual SWD2 prepared edit. Only after a successful stamped
owner+delta commit, assign the preplanned inventory and next generation
infallibly. No hit or rejection discards stock plan; action-only pose and
both worlds of data remain unchanged. The returned placement is actual
EditReceipt + remaining count + paired generation. A deliberate successful
remove is destructive **no-drop/no-refund**, not survival mining.

Craft calls the actual pack's `Inventory::craft_named`: all ingredients
consume and insertion must fit in the same local inventory plan before
commit. Recipe is exact immutable named declaration, no executable callback
or hidden grant. Every successful craft/placement/removal advances the
paired generation exactly once, craft alone does not advance scene or
delta revision. All other mutation, including movement/window, is behind
the same owner with checked horizon; pending transition bars stock/edit/
snapshot; dirty pair bars **all** window shifts (even craft-only dirty).
Local walk/look/jump/checked teleport share the frozen controller.

## NWP2 checked snapshot (little-endian, distinct format)

| Offset | Bytes | Meaning |
|---:|---:|---|
| 0 | 8 | NWP2, version2, three zero reserved bytes |
| 8 | 8 | nonzero paired generation |
| 16 | 32 | exact assembled NMOD1 pack fingerprint |
| 48 | 32 | exact pack registry fingerprint |
| 80 | 32 | SHA-256 exact approved mapping policy with pack/scene registry bindings; literal policy version includes no-drop semantics |
| 112 | 16 | explicit nonzero original world identity |
| 128 | 4 | signed original seed |
| 132 | 32 | SWD2 generator fingerprint |
| 164 | 32 | original scene registry fingerprint |
| 196 | 16 + bounded payload | one SWD2 record |
| next | 16 + bounded payload | one NMIN record |
| end | 4 | CRC-32/ISO-HDLC of the complete preceding envelope |

Each record header is exact four-byte kind (`SWD2`, `NMIN`), u32
length, and the same nonzero paired generation. Inner existing codecs
validate canonical signed SWD2/base/identity/CRC and exact NMIN slot/raw/
stack/pack/CRC. Require SWD2 revision ≤ paired generation. No unknown
records, duplicate parts, padding/trailer, mismatched generations, old
NWP1/SWD1/SWD2/NMIN-alone or identity migration. Exact selected pack,
expected seed/world and canonical original registry required to reopen.
The codec is deterministic checked data **not authentication**, and does
not prove gameplay history of a deliberately crafted valid snapshot.
Reopening is explicit from one complete pair and fresh actual owner; pose
is explicitly supplied, not durable inventory/world data. Process-local
revision/owner/dirty stamps intentionally reinitialize; persistent pair and
delta revisions retained.

**No disk persistence yet.** `snapshot()` gives one bounded checked pair
buffer only, not a save ACK. It never clears dirty state or calls
`acknowledge_edit_readback`. No SWD2/NMIN independent write, authoritative
primary, fsync, CAS, auto-save, fallback, or migration. `load()` means
fresh validated in-memory reopen, not a durable receipt. Independent
reopens intentionally have separate owner IDs; this source-only codec is
not a cross-process exclusive store or duplication protection. Future disk
adapter must hold exact private directory lease and publish **one NWP2
blob** with old-byte CAS, staged fsync, atomic publication, exact readback,
whole-resident validation before stamped ack and paired generation advance
of saved horizon; uncertainty remains blocked (no silent previous/partial
fallback). This experiment stops before that separate reviewed step.

## Resource bounds

- Existing SWD2 approved 18 hot sections (147456 payload B), bounded owner
  pool 319668 B with 39 slots and 2 jobs in regular tested profile.
  No second active world or separate gameplay engine; Pack and Registry
  are borrowed immutable, allocations of assembled Pack remain subject to
  existing parser limits.
- Inventory fixed 64 inline slots ×4 B plus pack fingerprint/revision;
  one preplanned inline clone and actual existing 256 B slot scratch,
  no extra heap stock plan. Immutable approval policy is tiny fixed metadata.
- SWD2 max16384 sparse entries, wire108..262252 B; NMIN exact44..300 B.
  NWP2 384..262784 B. Encode retains at most one inner SWD2 and one inner
  NMIN while allocating one outer buffer. Exact capacities checked
  (outer+inner maxima 525336 B), live delta backing reported separately,
  owner/registry/stack/caller's external snapshot copies/allocator/driver
  overhead not included. Existing inner encoders enforce separate
  backing+wire limits. These are logical/explicit backing bounds, not RSS.
- No performance or power comparison claimed. Actual host Mesa rendering
  used for validation; ARM64 API29 link-only proof is not execution on ARM
  or a physical phone.

## Reproduction

`prepare.py` checks the exact prior SWD2 manifest and every frozen leaf,
generates the reviewed tree without modifying it, independently checks all
reviewed generated hashes, then copies the exact pinned NMOD1, v1/v2
registry/sha256, crafting source and sample. Adds only these new authority,
codec and test files to scratch. No downloaded data/assets/third-party
dependencies, no new production export. Run `RUSTC=/path/to/verified/rustc
./run.sh /scratch/output` on x86_64 host with Mesa EGL/GLES; for
`./run-arm.sh` additionally set `NDK_LLVM` to verified r27c API29 LLVM bin.
Tests use only synthetic original sample terrain/inventory/manifests. No
user saves or external service accessed.
