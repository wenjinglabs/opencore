# Original world slots and approved material migration (prototype)

**Not a new engine.** This is an isolated storage boundary for adapting the
existing original Rust voxel slice to explicitly supported native mod materials.
The current APK, VXL1 format, controller, terrain, collision and renderer are
unchanged. No Minecraft code/assets, Java mods, imported worlds, package
execution or compatibility claims. All fixtures are original and synthetic.

## Scope and safety model

- Slot 0 is exactly the existing `voxel-opt/native/world.rs` World; its
  existing VXL1 checked load/save, generated terrain, seven material IDs,
  collision occupancy, mesh and revision logic are reused unmodified. Slot 0
  never becomes a VXS2 world. Its explicit legacy edits continue normally.
- Slots 1..3 are independent, bounded 32×24×32 worlds. Explicit creation uses
  the SAME existing legacy terrain generator. Explicit migration copies the
  current legacy world or validated external VXL1 bytes; neither path changes
  the original. No silent overflow, eviction, slot replacement, deletion or
  automatic migration. Slot index is part of the typed save header.
- The original ID→material mapping is **not** a Minecraft mapping:

  | VXL1 | Original state | Solidity |
  |---:|---|---|
  | 0 | opencore:air | air |
  | 1 | opencore:green_surface | opaque full cube |
  | 2 | opencore:brown_fill | opaque full cube |
  | 3 | opencore:gray_rock | opaque full cube |
  | 4 | opencore:pale_grit | opaque full cube |
  | 5 | opencore:brown_column | opaque full cube |
  | 6 | opencore:green_canopy | opaque full cube |

  All six original solid colors are numerically identical to the original
  source palette, including the solid opaque canopy. In particular there is
  no claim to implement Minecraft grass, logs, leaves, transparency, opacity
  metadata or any shape other than an original cube.
- NMOD1 continues declaring **storage-only** states. A separate, caller-owned
  engine policy explicitly approves individual exact declared state rows
  and an original RGB color to be interpreted as an opaque solid full cube.
  Never derive this permission automatically from a package or its names.
  The merged registry-v2 contains these exact approved states and the seven
  original names only (plus its internally fixed builtins, which are NOT
  available in the playable material table). Unapproved/unknown states,
  undeclared properties, non-block items and all Minecraft builtin state
  codes fail closed. Maximum 4,089 approved custom rows.
- Registry extension IDs are sorted deterministic u16 IDs beginning at 256.
  Adding original materials can shift a pack's registry codes. Item binding
  re-resolves the exact canonical state from the original pack registry by
  text. It never interprets an item ID or blindly copies a pack state ID.
- Full pack SHA-256 identity includes exact canonical package version and
  content; registry SHA-256 covers merged ID→state mapping; material-policy
  SHA-256 covers these plus sorted raw ID, solidity and exact f32 color
  bits (original palette preserved). A private-field BoundMaterial carries
  policy identity. Equal numeric IDs from a changed policy or pack are
  rejected. It is an accidental-mismatch guard, not an authenticity token or
  sandbox for malicious Rust code.
- Hot occupancy can compare one validated u16 cell against the cached air ID.
  Out-of-bounds get is None and `solid` is false, matching the original
  world cell semantics; the existing game is still responsible for enforcing
  world walls and floor. No unsupported shapes are represented. The immutable
  dense slice can serve future mesh/collision code; no per-cell string
  parsing, hash lookup, policy fingerprint or material enum dispatch is
  required to test occupancy. No mutable TypedWorld borrow escapes the
  owner (which would allow swapping different slot occupants externally).

## API

```rust
use slots::{Catalog, Approval, WorldSlots};
let pack = slots::manifest::assemble(&[demo_nmod])?;
let approved = [Approval {
    canonical: "native_demo:amber_tile\tfinish=matte",
    rgb: [230, 141, 47],
}];
let catalog = Catalog::new(&pack, &approved)?;
let mut worlds = WorldSlots::from_legacy(vxl1_bytes, catalog)?;
worlds.migrate(1)?; // explicit COPY, slot 0 unchanged
let tile = worlds.catalog().bind_item(
    &pack, pack.item_by_name("native_demo:amber_tile").unwrap(),
)?;
worlds.edit(1, 16, 8, 16, tile)?;
let saved_new = worlds.export(1)?; // complete bounded byte buffer
let saved_old = worlds.export(0)?; // exact original VXL1 bytes
```

This prototype does not place the item through a gameplay inventory transaction
yet. A subsequent integration should bind actual inventory consumption and
world edits in one validated commit, and have ONE existing player controller
and renderer read the shared storage interface. No independent simulation,
mod execution, or silent changes to gameplay behavior are introduced.

## VXS2 codec, version 1

Fixed 49,268 bytes, all integers little-endian. Bytes 0..4 magic VXS2;
4 version=1; 5 slot (1..3); 6..9 width/height/depth (32/24/32);
9 registry-version=2; 10..12 reserved zero; 12..16 seed; 16..48 exact NMOD
pack SHA-256; 48..80 approved merged registry SHA-256; 80..112 material policy
SHA-256; 112..49,264 exact 24,576 consecutive u16 IDs in original y,z,x
order; 49,264..49,268 CRC-32/ISO-HDLC of all preceding bytes. This is a
deterministic, versioned full state snapshot, not MCSR/MCS2 and not an MC
save codec. Caller must supply the exact same catalog; it is not an embedded
package or content distribution file. Revision restarts at 1 on new/import
and is expressly process-local.

Load checks slot availability, fixed length, header, identities, checksum
and every known approved code before constructing a replacement object.
Invalid imports leave all slots and revisions unchanged; successful imports
create only in vacant matching slots. No APIs mutate an existing slot from
someone else's serialized file. Edits increment a checked u64 revision only
after a valid changed cell; failures and noops leave the same revision.
The checksum detects accidental corruption, not deliberate tampering.

Save is complete-buffer **in-memory** atomicity, not file durability. There
is no filesystem API in this experiment and hence no overwrite risk to
existing on-device saves. Future Android integration must allocate separate
slot paths, validate both original and new snapshot before write, use a
unique same-directory temp file and fsync+atomic publication (create without
overwrite for a new slot), keep originals intact on migration, define crash
recovery and invalidate renderer caches at slot switch/import. Do not
mistake the present codec for those on-device crash guarantees.

## Bounded memory, tests, and integration gate

Original slot dense cells: 24,576 B, VXL1 saved bytes 12,304 B. Each typed
slot has 49,152 B direct validated u16 storage, VXS2 saved bytes 49,268 B.
One original plus three typed slots resident cell backing is 172,032 B max
(168 KiB). No automatic widening of the original world. Explicit typed
storage doubles per-cell backing; this is a semantic expansion, **not** a
memory/speed win. The small sample 9-material table has 144 B backing
(16 B per Material on this target; actual capacity API available) shared
across typed slots, no per-cell fp. Registry strings, pack manifest, metadata,
allocation headers, stacks and save buffers are additional; no process RSS
claim. New/migrate-from-bytes may temporarily hold a 24,576 B legacy world,
and migration obtains one temporary 12,304 B VXL1 save for the existing
unmodified seed field. Import validation borrows the existing serialized
buffer and allocates typed cells only on pass. Max file and slot limits do
not promise hard allocator/process limits or recovery from physical OOM.

Host Rust 1.97: 18/18 tests, comprising six new integration groups and 12
inherited original World/registry/SHA checks. Explicit all-cell parity at
four original seeds, after all-cell edits, and independently seeded new
worlds, 65,536 raw code boundary checks, exact codec, cross-pack/policy
identity, repaired-CRC malformed ID/header and rollback. ARM64 Android
Rust object cross-compilation passed (not physical-device execution).
The user's original default APK is unaffected. No FPS, power or actual
mobile performance claims.

Run via `RUSTC=<rustc> ARM64=1 ./run.sh` (ARM64 target optional).
