# Validated 3D window + pose transition (isolated source-only)

Exact original controller, signed 3D actual MCC1 payload owner and conservative
streaming budget gate. No production changes, game client, imported states,
official assets, persistence, renderer/GPU budget, Android runtime or
Minecraft compatibility claim. The immutable controller and owner sources
are checked by SHA-256 and copied into a new scratch compilation directory.
Only narrow appended child modules are introduced in that scratch source;
original files unchanged. Existing one-layer production route unchanged.

## Transaction contract

WindowSession owns one BudgetedOwner and the exact shared Game<PlayWorld>
controller. Uses original local minimum-corner integer anchor (X/Y/Z) and
bounded extents from LocalFrame. Original Policy requires exact canonical
registry entries: seven original opaque cube types and original air.
Every unsupported code (including builtin raw zero), missing cell and
outside cell is a barrier. Read-only world methods use actual committed
owner integer block lookup; no mutable owner or pose accessor, no staged
slice accessor, no edit control bits. Existing view/cell/frame/stamp and
projection readers see committed authority. Constructor explicitly takes
ownership of supplied candidate (not an already attached session); rejects
pending candidate, invalid registry/initial pose. No implicit spawn.

- **Begin** takes explicit validated target Frame, same shape per underlying
  owner, and either KeepPose or Teleport(chosen target-local f32 feet).
  For KeepPose, per-axis signed integer old-min minus new-min delta
  applied to local f64 representation, then convert to f32 and verify
  exact forward **and reverse** equality. Even a tiny fraction lost in
  intermediate f64 near large integer is refused. Unchanged axes preserve
  exact f32 bits (including signed zero). No global f32 conversion. Global
  display remains f64 only, not used as pose authority. Wall and shared
  body interval endpoints must both fit target. Invalid/nonfinite/unsafe
  position refused before reservation; actual owner checks target/shape,
  dirty/pinned outgoing, exact ticket and bounded reservations.
- Actual owner begin reserves entering hot cells. Only worker job keys
  returned; caller reserves real bounded encoded job and submits via
  actual stage. Actual MCC1 parse, registry, CRC, exact origin, valid
  canonical data, hot allocation and metadata proof as in existing owner.
  Pending stages not exposed to controller or renderer. An existing
  active move can be superseded only if actual budget and owner accept
  replacement; failed begin preserves prior plan.
- **Pending movement explicitly frozen**: normal player step and same-
  window local teleport return Pending during the transaction. This is
  deliberate isolated deterministic proof, not proposed production
  concurrent streaming behavior. Caller can read old committed frame/
  pose/geometry but cannot advance or change it until commit/cancel.
  Original controller is otherwise unmodified. Stage failure or
  cancellation does not move feet, angle, velocity, or publish an
  incomplete window. Explicit cancel drops internal stages; live external
  job memory stays reserved until actual buffer Drop (existing budget
  gate). Stale or foreign jobs cannot alter current window.
- **Commit** checks exact pending ticket and candidate; KeepPose revalidated
  against unchanged current pose. Narrow crate-private owner extension
  commit_clear_pose accepts chosen target-local feet and exact original-air
  bound code, not a public raw staging view or caller-computed air mask.
  It requires exact target and complete actual pending plan, exact bound
  registry fingerprint/canonical original air. Independently recomputes
  finite target wall and shared controller::body_cells intervals *inside*
  the gate. Global integer body box endpoints checked within target and
  bounded 2 × 3 × 2 (at most 12 cells). For each exact cell, use committed
  retained owner section if overlapping, otherwise exact staged decoded
  section for that entering key. Reject missing/wrong-key/incomplete,
  out-of-bounds, non-air (including unsupported raw zero), or stale
  candidate. No raw staged cells leave the gate. Underlying exact
  owner.commit then validates all remaining stamp/slot/payload
  associations before publication.
- **No fallible operation after successful commit**: underlying owner
  moves actual hot payloads and drops outgoing, budget gate releases
  actual internal pending reservation, then shared controller's existing
  infallible commit_validated_pose updates local feet with new minimum
  anchor. KeepPose preserves yaw, pitch and vertical velocity exactly;
  Teleport retains yaw/pitch but resets velocity explicitly. No second
  fallible constructor, allocation, preflight, implicit free spawn or
  stale cache refresh between owner publication and pose update. Pending
  record cleared. Public Session mutable borrow serializes the transition.
- For explicitly chosen **same-window teleport**, use teleport_current
  with no pending transaction and exact committed shared controller
  collision check. Does not mutate owner/frame/stamps or budget. Finite
  body clear only; preserve camera angles and reset vertical velocity.
  Underlying begin retains existing same-frame NoChange refusal.

Dirty/pinned **outgoing** section blocks movement via existing owner;
retained overlap retains exact raw cells/full stamp, including dirty/pin
metadata. This read-only controller creates no edits by itself. Tests use
existing actual owner API before transferring candidate to exercise dirty/
pinned cases; no physical save or edit integration claimed. Future
production concurrent movement, renderer upload retirement, durable saves,
UI and real-device performance need separate integration proofs.

## Evidence

From source directory, generate into a *new* scratch directory:

    python3 prepare.py /tmp/new-window-pose
    rustc --edition=2024 -O --test /tmp/new-window-pose/verify.rs -o /tmp/new-window-pose/tests
    /tmp/new-window-pose/tests --test-threads=1
    rustc --edition=2024 -O /tmp/new-window-pose/verify.rs -o /tmp/new-window-pose/probe
    /tmp/new-window-pose/probe

Optimized Rust **43/43** tests passed: 32 pinned prior owner/budget/
codec/controller/world tests +11 additive transition/precision tests.
Independent integer/fraction oracle 86,709 cases across signed anchor
translations in all three axes near f32 exponent boundaries/random
local values, subnormal tiny fractions and zero-delta signed-zero bits.
Four selected signed/extreme XYZ overlap round-trips with bit-exact
camera/vertical velocity and exact retained stamps/cell arrays. All 32
supported shape transitions verified actual decoded contents; exact
3,000 shared original readonly Walker trajectory and projection steps
(with nonfinite/clamped controls) match new session without pending.
Including mixed retained/staged body seam, raw-zero unsupported/solid
in either side, clear explicit teleport, exact frozen-pending old pose,
incomplete commit, actual late CRC, stale job after cancel & still-charged
lease, low-budget refusal, failed supersession, dirty/pinned outgoing,
retained dirty+pinned exact stamp, nonfinite/precision/wall refusal,
wrong target/air/registry narrow internal gate denial, explicit same-
window teleport only after committed-body proof. On failures compare full
committed section arrays and stamps, epoch and all six pose component
bits, not digest-only approximation.

Host original synthetic probe executes actual begin/stage/commit and
global pose invariant. Android ARM64 API29 full cross-link (Rust1.97, NDK
r27c, max page size 16384) passed with four PT_LOAD aligned 0x4000 and
libc/libm/libdl imports. Cross-link only, no physical ARM/Android runtime,
FPS, memory/power or gameplay performance comparison. Independent
budget/mesh results remain separate.
