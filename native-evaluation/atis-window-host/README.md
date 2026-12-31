# ATIS exact read-only signed section window (host evaluation)

Source-only integration experiment. Reuses immutable original
[signed-section Frame and generic Game controller](../signed-section-game)
and existing [metadata residency planner](../section-residency), not a second
controller or a modified production owner. The existing dense MCS2/MCC1
Owner is intentionally **not** used for imported content: it cannot
represent unsupported canonical identities without coercion. Instead this
isolated owner keeps exact [ATIS ImportedSection](../anvil-typed-import/CODEC.md)
payloads read-only, with one cached original-policy byte per distinct local
entry (not one byte per cell). No Android/app changes, rendering pipeline,
asset conversion, imported gameplay compatibility, user-world mutation/writes,
mod/Java execution, edits, storage migration or file durability.

## Identity, access, and original policy

The prior original signed host authorizes exactly the eight ORIGINAL
canonical rows: fictional original air and six approved opaque cube
materials plus the explicit matte amber tile. This experiment compares the
separate exact resource name and sorted property values to that **same
original policy**. No untrusted-to-TSV conversion, numeric registry ID
conversion or implicit property fill. Builtin storage mapping does not grant
gameplay semantics. In particular Minecraft's own air and stone storage
IDs, mod unknowns, and original names with changed or extra properties are
NOT approved original materials, even when a builtin storage ID exists.
All other exact identities are preserved and act as non-playable barriers;
there is no flattening into placeholder air/solid identities. Original
fictional approved states may have no v2 builtin mapping; policy permission
depends strictly on canonical original identity, not storage mapping.

Each query maps local signed coordinates via the existing Frame:
short local f32 player frame, signed integer global anchor and Euclidean
div/rem across zero, exact x-fastest then z/y local index. Immutable ATIS
local packed index selects cached policy classification. Missing, outside,
or unsupported are solid for collision and terminal barriers for the
original DDA, never ray pass-through. One fixed Y layer, no inferred sky
or below-world air. The public host Session rejects edit/unknown action
pulses before any camera/pose changes; the underlying PlayWorld independently
refuses remove/place. Only actual original navigation and jump control,
with explicit initial/teleport known-air body, no hidden spawn. Original
controller's exact frame rebase refuses fractional loss.

## Atomic bounded window

For this milestone radius≤4 (at most 81 committed sections, existing
Frame's signed coordinate domain with stricter full 16³ extent bound).
Fixed layer/radius, exclusive synchronous Session mutation. Caller supplies
exact ordered entering delta of existing Window<true> planner; duplicates,
missing/extra/overlap replacement, wrong origin, invalid and foreign layer
fail. Every incoming ATIS envelope is fully decoded (including CRC, identity,
mapping, every index) and origin checked. Precompute all entering policy
classes, including non-body far corners, before body preflight against
retained or staged exact states. No body position outside/unknown permitted.

Logical bounds: max owned count 2×area, input and payload capacity hard
configuration ceilings64 MiB each; exact old+new count, total caller-owned
input length, conservative envelope length +32×local-entry capacity for
all incoming decoded descriptors/policy bytes charged before any decoding;
observed capacities checked again against precharge and configured limit.
This is logical requested/observed capacity, not allocator-internal transient
or whole-process RSS guarantee. All new staging/owner vectors reserve
fallibly. Reused planner's small original bounded metadata allocations
remain unchanged. Complete target body and payload validation, preallocated
next resident metadata, and exact request-bound acknowledgements precede
atomic planner commit. After commit only infallible bounded moves of
retained/staged immutable payloads, sorting and validated pose update. No
fallible edit or load follows. Failed attempts drop staged objects; old
visible payloads (all cells), section stamps/generations, frame, pose, epoch
and successful-capacity counters remain unchanged. The private planner's
request counter may advance, never exposes a partially committed window.

## Verification

```sh
cargo test --offline
cargo build --release --offline
target/release/atis-window-probe synthetic
target/release/atis-window-probe actual /private/closed/smoke-world
target/release/atis-window-link-probe
```

All synthetic content authored within source (ephemeral Anvil codec3
region → checked inflate interface → NBT → exact import → canonical ATIS
→ host window). No game assets or actual world bytes included. The independent
actual route audits the previously authorized locally generated, already
closed pinned 1.21.8
[normal-world fixture](../mc-headless/qa/NORMAL-WORLD-WORKLOAD.md).
Host-only closed x86_64 region reader validates basename and uses
nofollow/nonblock + file metadata checks, not a race-safe live-world
reader. Actual region read/inflate/NBT/import/ATIS decode produces only
aggregate counts. No actual state names, positions, fingerprints, block
arrays, region records, screenshots or ATIS frames written or published.
Previous [independent ATIS reference](../anvil-typed-import/CODEC.md) already
checked all canonical actual cells against the two separate Python parsers.

- Full host crate 32/32 tests passed (three new directed tests plus 29 inherited controller/planner/owner/world tests). New directed tests compare canonical names and exact typed properties
  and policy lookup for every cell of the authored 9-section signed route
  and each moved window. Physical original controller seam crossing through
  signed global zero, exact anchor rebase/global pose, overlap stamp
  preservation; original DDA stops at unsupported in front of deliberately
  placed approved solid vs a known-solid ray hit (read-only refusal).
  Public edit pulses leave full state unchanged. Unknown original variant,
  unknown non-Minecraft, known Minecraft air and stone remain barriers.
- Final non-body corrupt CRC after preceding staged loads, valid wrong-origin,
  wrong layer, duplicate/missing/extra, blocked unauthorized body, NaN,
  budget/limits, impossible keep-pose, far bound overrun all leave exact
  committed palette keys, indices, stamps/fingerprints, pose/epoch and memory
  counters unchanged. Fresh retry succeeds, explicit far teleport near
  signed ±30m full extent remains exact in local frame. Synthetic approved
  original air remains accepted despite unsupported *builtin storage*
  mapping, proving policy separation in both directions.
- Actual read-only: **9 closed chunks, 216 sections, 884,736 exact canonical
  cell roundtrips** through ATIS. 702,586 storage builtin cells; 182,150
  storage-unsupported. **All 884,736** are unauthorized under prior
  ORIGINAL-only game policy; approved original air/solid counts both zero.
  A separate complete actual single-layer 9-section activation attempt
  rejects BlockedPose, no resident/game state exposed. This is a deliberate
  fail-closed result, not vanilla/mobile modpack gameplay.

## Logical memory result, authored signed route only

9 active sections (36,864 cells), same compact local identities incl
unused fixture keys and one policy byte/entry. Initial, seam move and
far teleport each retain **16,578 B** owned payload backing. For context
9×4096×u16 direct cells alone would be 73,728 B, but that reference does
not hold these unknown identities by itself. Successful old+incoming
actual retained max33,156 B; conservative reserved payload max35,424 B;
max incoming ATIS caller bytes16,542 B, max logical metadata capacity
9,224 B. Shared builtin table, caller-generated synthetic buffers,
excluded allocator/stack/other process memory; not a same-workload
renderer/FPS, power or whole-process performance comparison. Actual
inspection is NOT committed gameplay-window memory; largest separately
decoded actual section 4,807 B (ATIS, no window activation).

Host x86-64 synthetic route executes. ARM64 Android API29/Rust1.97/NDK r27c
cross-link proof of full synthetic region/inflate/NBT/ATIS/window/controller,
libz/libm and four 0x4000-aligned PT_LOAD segments. The first cross-link
reported a lint-only conflict with inherited dense Owner's architecture-gated
hardware CRC unsafe function. Scoped allow on that inherited source module
only resolves it (new window/fixture modules deny unsafe; no dense owner/
cold-CRC invocation or change). Final cross-link passes;
no physical ARM execution, rendering, FPS, battery, FCL or game/modpack
compatibility claim.
