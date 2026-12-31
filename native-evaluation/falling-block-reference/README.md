# One isolated falling-sand trajectory: fitted original reference

This is an original bounded reference model for EXACTLY the tested vertical
falling-sand column, not Minecraft's physics implementation. It uses the
stable discrete [scheduled-tick queue](../scheduled-ticks/README.md), with
both Sorted and Wheel checked for identical outputs; the sorted baseline
remains the chosen generic scheduler. No copied engine code, APK work or
general behavior claim.

## Observed model and scope

Initial sand block (8,205,8) rests on temporary stone support (8,204,8).
Floor stone (8,200,8); eventual settled sand (8,201,8). Frozen support
removal at actual gametime 88 leaves the original block at offsets 0 and 1.
First falling entity at offset 2. Observed positions/motions support the
following fitted recurrence for the limited column:

    spawn position y=205.0, velocity y=0.0
    next_velocity = old_velocity - 0.04
    next_position = old_position + next_velocity
    stored_velocity = next_velocity * 0.98

The first measured displacement is 205→204.96 (0.04), with stored motion
−0.0392 (factor 0.98). The next and later airborne measurements match
the ordered binary64 recurrence. First potential floor crossing occurs at
offset 16 (candidate position 200.62022794075045 < floor top 201); the model
then settles. The model uses an inferred delay2 scheduled event, applies
one fitted step at first observed entity tick, and advances exactly one
tick at a time. The observational data do not prove the actual server's
internal spawn-vs-tick order or that the fitted constants generalize.

Only that coordinate/topology and single frozen support removal are
supported. No extra edits, reattachment, lateral forces, air/ground entity
interactions, other falling blocks, collision exceptions, fluids, damage,
inventory, persistence of in-flight entities, or general physics.
The independent synthetic entity-layout experiment is not this model.

## Tests

    rustc --edition=2024 --test -C opt-level=2 -C overflow-checks=yes main.rs -o /tmp/falling-block-tests
    /tmp/falling-block-tests
    rustc --edition=2024 -C opt-level=3 main.rs -o /tmp/falling-block-model
    python3 test_reference.py /tmp/falling-block-model

Eight Rust tests pass (including five shared scheduler tests) for exact
observed endpoints/phases, both queues, checked tick overflow and rejected
unobserved actions. Four Python tests independently generate synthetic
protocol traces, reject invalid frozen clocks/control/entity counts/raw
decimals, prove even one ULP numeric change is detected, and validate
saved-state provenance. No tolerance is used for actual comparisons.
Independent review also passed 5,040 synthetic states, eight invalid traces,
and 19 hostile report mutations.

## Actual official Minecraft 1.21.8 trace

The separately authorized official dedicated server
([QA protocol and aggregate evidence](../mc-headless/qa/FALLING-SAND.md))
used the isolated clear 48³ controlled volume and one entity, no player or UI.
Frozen one-tick commands and bracketed gametime queries verify each sampled
step, support/floor controls, unique falling entity and exact
decimal Pos/Motion values. The wrapper verifies official pinned jar and
metadata, both clean save/exit phases, exact snapshot hashes and audited
margin evidence, and exact target block state IDs/properties; no raw game
data is included here.

    python3 verify_reference.py --model-bin /tmp/falling-block-model --report /path/to/private-report.json --snapshots /path/to/private-run

Actual output (all storage local/private):

| comparison | observed | mismatches |
|---|---:|---:|
| Frozen observations (T88..106, including initial) | 20 | 0 |
| Airborne entity position/motion samples (offsets2..15) | 14 | 0 |
| Binary64 components (xyz position and xyz motion) | 84 | 0 |
| Final saved target block cells (temporal, restart) | 8,192 | 0 |

Every recorded decimal is independently checked to roundtrip to its
recorded numeric binary64 value. Model numeric values are compared
bit-for-bit, including horizontal 8.5 coordinates and zero motion.
Maximum absolute numeric error was 0.0, **no tolerance used**. First
entity y204.96/velocity −0.0392, last airborne y201.14308973545965/velocity
−0.48286179470919194; original block until offset1, landed from offset16
through18. Both generic queue implementations agree. QA separately audited
221,184 margin block cells and both exact saved snapshot hashes. The
restart proves only actual final landed block persisted; it does not
establish native entity save or an in-flight entity restart.

No game files, raw private trajectory/grid, logs, worlds, JAR or executable
binaries belong in this source-only repository packet. No performance claim.

Independent source audit: `python3 independent_actual.py /tmp/falling-model PRIVATE_REPORT PRIVATE_RUN_DIR`.
Root repeated the independent model and actual provenance checks, 5,040
additional synthetic observations, eight invalid/overflow traces and 19
hostile report mutations. No raw private report, coordinates grid or entity
record is committed. The fitted trajectory is one exact observed case.
