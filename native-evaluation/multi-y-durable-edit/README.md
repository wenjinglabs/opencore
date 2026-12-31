# Original multi-Y durable editable scene (source-only prototype)

An isolated shortest-path integration of the previously reviewed 3D scene,
exact shared first-person controller, signed bounded BudgetedOwner, original
multi-Y terrain and float GLES3 Presenter with the earlier 0.19 sparse
prepared edit + guarded durable CAS store design. This is **not** production
APK/JNI/Android UI, Minecraft import, Java mods, finite-stock inventory,
survival compatibility, real ARM execution or a whole-game performance
claim. Released app stores, existing SWD1/VXL/NWP1, original 3D JNI and
production files remain unchanged.

## Model and exact wire

* Same actual original `Game<OwnedWorld>` (not a duplicate engine), exact
  prior bit-level physics and ray action extraction. Optional edit state in
  the one active world. All 8 original internal material IDs 0=air and 1–7
  approved full cubes only. No foreign material mapping or unknown-as-air.
  Collision/raycast unloaded/unsupported barriers unchanged.
* Fixed radius1, height2 (18 actual hot sections) using existing signed
  section center bounds, with section X/Z ±1,875,000 and Y −64..63.
  Local anchor rebases preserve exact f32 pose rules. Global voxel lookup
  uses Euclidean div/rem; local index x + 16*z + 256*y. Cross-layer edits
  and equal x/z/cell with distinct Y never alias. No flattened height or
  global f32. One materialized incoming MCC1 payload at a time with existing
  staged owner/worker lease budget, and one overlay materialization of
  generated base per section (no second full hot world).
* SWD1 cannot encode section Y; **new explicit incompatible SWD2**, no
  automatic migration/relabel/fallback. Fixed 104-byte header:
  `"SWD2"`, version/reserved bytes 02 00 00 00, seed i32 LE,
  generator identity 32 bytes, exact registry fingerprint 32, nonzero
  caller-owned world identity 16, revision u64 LE, entry count u32 LE.
  Each 16-byte LE entry ordered strictly by (signed x i32, y i32,
  signed z i32, cell u16), original generator base u8, current value u8.
  CRC32 LE over exact preceding bytes. Canonical sorted unique keys, no
  no-op entries, bounds/known state/identity/base/CRC/length checked before
  allocation/publication. Max 16,384 entries; wire max 262,252B; empty
  wire 108B. Returning to base removes row but revision advances.
* Generator identity SHA256 of the domain, exact ordered original material
  declaration and exact single pinned terrain formula (same function
  used by the original scene's raw generator and sparse delta). Exact
  registry fingerprint separately binds canonical original names and
  explicit unsupported sentinel; future different policy mapping/terrain
  formula requires a new explicit format/identity/migration. Identity and
  CRC checks are compatibility/integrity, not signature/authentication.
* Same previous 0.19 guarded store code mechanically adapted only for
  SWD2 wire max and new directory/file namespace. Trusted caller supplies
  anchored app-like filesDir FD (same UID/GID exact 0700 or 0771);
  create fixed private0700 child `opencore-swd-private-v2-3d` and nested
  `streaming-world-delta-v2-3d`; held cooperative exclusive lock,
  `world.swd2` primary plus exact previous/pending/backup-pending names.
  No access/overwrite to `opencore-swd-private-v1` etc. No arbitrary
  user path/remote/multiplayer. This is one fixed original store identity
  per namespace; incompatible world/seed/registry fails closed.

## Transaction and lifecycle

`Durable::create` builds actual checked initial Game/pose and bounded
owner first, then explicit no-clobber initial empty revision1 store.
`open` loads only validated authoritative Ready primary and explicitly
re-establishes exact file + directory sync/readback for a primary possibly
published before a prior process exit; validates exact same generator and
materializes saved sparse rows on actual initial section data. No implicit
create, previous fallback, repair, hidden alternate spawn or auto-save.
Saved pose/material selection are **not** durable; caller chooses explicit
center/local pose and process-only original material.

* `edit_ray(expected_scene_rev,expected_delta_rev,action=1|2)` guards
  current pose revision, pending status, selection, known target/air and
  existing player overlap policy. Exact shared ray-only method preserves
  current pose bits (including f32 tiny-negative angle). Get exact
  stamped current owner cell; exclusively prepare delta revision/current/
  base/capacity/growth before actual owner edit. Any refusal drops plan
  without logical mutation or retained new backing. After successful
  exact owner edit, infallible prepared delta commit and scene-revision
  advance; no new fallible work between hot edit and delta commit.
  One synchronous mutable owner; not a transaction across arbitrary
  FFI/panic/device power fault. Test-only fault/direct-cell hooks absent
  in normal ARM probe.
* Dirty global saved revision or any dirty section blocks **all** window
  shifts, even overlap-only, and ordinary close. Staged windows use
  existing exact budget reservation/immutable token, one checked
  materialized overlay per actual incoming MCC1, body-safe publication
  only after complete incoming data. Incomplete, stale, corrupt, or
  budget-refused stage leaves committed anchor/pose/stamps/payload exact;
  pending freezes ordinary input/edits/save. Explicit cancel/shift.
* `save(expected_live_rev, expected_old_digest)` additionally compares
  all exact previous authoritative bytes CAS, not digest alone. Private
  pending candidate retained under same store lock and global blocked
  latch; actual file write/sync, exact previous backup, atomic no-clobber/
  replace publication and directory sync, actual Ready exact readback.
  Full current committed resident cells equal canonical generator+delta
  before stamping owner clean; each dirty section recreated canonical
  MCC1 and actual owner exact stamp/readback ack. Only after **all**
  required acknowledgements does global saved revision advance and unblock.
  If a later internal stamp/snapshot ack fails, some already durable
  section flags may have been cleared but global saved revision remains
  old and all edit/shift/ordinary close blocked. The exact candidate can
  be reconciled again; no unsaved payload eviction.
* `reconcile(expected_live_rev, expected_op)` explicitly selects only exact
  known candidate bytes or exact prior authoritative bytes **from Ready
  primary**. After a possibly published failure, explicitly re-sync
  verified exact primary fd + dir, then independent exact authoritative
  reload (no content write/rename/delete/retry or backup fallback). Candidate
  match finishes remaining ack; old match retains dirty live state and
  separately requested save is still required. Wrong/ambiguous residue/
  changed identity refuses and remains blocked. Actual pending residue
  is not deleted automatically. Existing cooperative same-UID lock guard;
  no defense claim against uncooperative same-UID namespace tampering,
  malicious mount/control or actual power-cut durability on every device.
* During blocked publication, existing local pose-only movement/look/
  current-window teleport and process-only material selection are permitted;
  no payload edits or window transitions. Save is tied to exact live
  delta/owner, not camera pose. Strict close consumes only clean exact
  Ready state and returns self on refusal. Explicit confirmed
  `abandon(true,live_rev,op)` on dirty/blocked Ready CPU drops volatile
  state and lease only; no disk write/delete/repair/fallback. Pending
  requires explicit cancel. Source-only trusted confirmation boolean;
  future UI/JNI must reintroduce exact one-use foreground consent/lease/
  generation/operation scoping, actual EGL lifecycle, no implicit fallback.

## Named memory/backpressure

18×8192 = 147,456B steady dense hot section payloads; existing normal
owner ledger cap 36×8192 + 3×8252 = 319,668B, slots39/jobs2. Tiny profile
18×8192 + 2×8252 = 163,960B, slots20/jobs1, supports init and stamped save
ack but refuses far overlap growth. Raw materialization scratch u16[4096]
(8 KiB) + u8[4096] (4 KiB) stack, plus existing codec wire/copy charged
in owner ledger. SWD2 sparse Vec exact entry growth preflight includes
old+new requested and actual capacity; construction rejects limits that
cannot encode/reopen any allowed full delta. Bounds track delta backing
and wire logical bytes, not allocator or process RSS. Explicit save
receipt separately names prior authoritative Vec cap, candidate cap,
actual readback cap (including one EOF byte), combined maximum
3×262,252+2 = 786,758B; delta backing and owner ledger peak separate.
Store inspection at most four bounded raw file reads (+ transient
codec decoded entry Vec) and bounded stack comparison; reconciliation
drops preliminary readback before exact sync/reload where practical.
No process-RSS/physical GPU/power claim; renderer attachment/cache/scratch
logical budgets same as previous original scene.

## Reproduction and evidence

`prepare.py` directly pins exact frozen terrain/scene/presenter, controller
ray-only extraction, v1 delta+prepared, store/adapter and prior host
source; recursively pins the actual 3D budget/owner/mesh dependencies.
Mechanically projects into a new scratch tree (old source not edited).
New generator/editor/durable, exact adapted store tests, actual independent
cell/wire/pixel+cross-process tests in this directory. Run in Dot's x86_64
cloud with verified Rust1.97, Mesa software EGL/GLES3 and NDK r27c:

```sh
RUSTC=/verified/rustc ./run.sh /tmp/new-swd2-host
RUSTC=/verified/rustc NDK_LLVM=/verified/ndk/llvm/bin ./run-arm.sh /tmp/new-swd2-arm
RUSTC=/verified/rustc ./run-independent.sh /tmp/new-swd2-independent
```

Host runs all prior adapted store publication/crash cuts, actual multi-Y
ray/save/reopen/dirty/capacity/CRC/stale/recovery/owner tests, previous
read-only scene gate unchanged except declaring additive private modules,
actual Mesa complete RGBA8+sampled quantized D24 against original independent
flat geometry and save/reopen. Subprocess exit cuts are actual process
termination in synthetic private dirs, not actual device power loss.
ARM link-only probe retains real store/CPU edit/save imports (no Android
JNI/UI/physical ARM runtime). See final `results/` for exact measured
proof and source manifest. No external user save/assets or raw pixels
are retained.
