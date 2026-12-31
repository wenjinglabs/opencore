# Direct lamp timing: one measured temporal subset

This separate original Rust model uses the stable [scheduled-tick queue
experiment](../scheduled-ticks/README.md), with both Sorted and Wheel
implementations checked for identical outputs. The generic benchmark keeps
Sorted as the baseline; this is not an APK integration or Minecraft's
actual scheduled tick algorithm.

The controlled topology is one direct neighboring source and lamp, no
dust or other sources/blocks. Initially powered and lit. A source removal
schedules a check four ticks later; a source restoration lights immediately.
When the check becomes due, recheck current source power before turning
off. A source restored before the due check stays lit. This is an original
model consistent with the observed traces: the real observations alone do
not distinguish internally canceling the old event from retaining it with
a power recheck. A second removal while a repowered event is still pending
is explicitly rejected (not observed). No general redstone update order,
interactions, pulse generation, duplicate scheduling semantics in Minecraft,
or other block behavior is asserted.

The model's step advances exactly one tick and processes due events before
the post-step observation. It does not change tick rate or skip ticks.
Checked overflow fails atomically. Native restart persistence is **not**
implemented or inferred here.

## Tests

From this directory, with installed Rust and Python:

    rustc --edition=2024 --test -C opt-level=2 -C overflow-checks=yes main.rs -o /tmp/lamp-timing-tests
    /tmp/lamp-timing-tests
    rustc --edition=2024 -C opt-level=3 main.rs -o /tmp/lamp-timing-model
    python3 test_reference.py /tmp/lamp-timing-model

Nine Rust tests pass (including five generic scheduler tests), direct
trace parity between both queues, checked tick overflow, rejected unobserved
second removal and strict input protocol. Four Python tests pass with
independently constructed synthetic input, including invalid frozen clock
brackets, malformed step/predicate/command records, wrong saved hash or
geometry, mismatched due-time output and invalid official provenance.

## Actual temporal server evidence

Authorized official Minecraft Java 1.21.8 dedicated server fixture
([official QA protocol and aggregate evidence](../mc-headless/qa/LAMP-TIMING.md)),
single redstone block at (8,200,8), directly adjacent lamp at (9,200,8).
Target Anvil section origin (0,192,0); clear 48³ margin at (-16,176,-16).
The actual server uses freeze, exact single-step commands and bracketed
game-time queries; version and official JAR SHA-1+size are pinned. A first
attempt had a report serialization failure and is not accepted as complete
proof. A fresh corrected run produced all expected observations and both
clean save/exit phases.

    python3 verify_reference.py --model-bin /tmp/lamp-timing-model --report /path/to/private-report.json --snapshots /path/to/private-run

Verifier requires exact fixture/scopes, geometry, both versioned successful
clean saves/exits, frozen source mutation markers, uniquely identified source
and lamp predicates, each single step's response and before/after/refreeze
game clocks, and exact snapshot SHA-256. It sends the validated action timeline
to the native model, which compares both generic queue implementations and
returns each predicted observation. Python compares all observations exactly
to the actual server report. The final two complete private block sections
are also compared to expected powered source/lit lamp and otherwise exact
air. The QA aggregate's clear margin count is cross-checked; the wrapper does
not independently execute Minecraft or authenticate arbitrary user-supplied
reports.

### Observed and reproduced

* Initial frozen game time T=83, lamp lit.
* Remove source at T=83: still lit at offsets 0,1,2,3; first unlit at
  offset 4 (T=87), still unlit at +5,+6.
* Restore source at T=89 while frozen: immediate lit, offset 0.
* Remove again at T=89, step to T=90 and repower at offset 1; lit through
  the original due time (offset 4) and offsets 5,6.
* Exactly 17 frozen observations, zero model-vs-actual mismatches, both
  queue implementations identical.
* Clean temporal save and separate real server restart: 8,192 final
  target block states checked, zero mismatches, 221,184 margin cells
  cross-checked via QA aggregate and both exact snapshot hashes.

The restart only demonstrates the actual final powered/lit saved state
persisted. It is not evidence for scheduled pending-event persistence,
pending age, or native world save compatibility. Scope is one direct
adjacent lamp trace, not a broader redstone timing/engine equivalence
claim. No performance extrapolation from the official server or model.

Keep the raw private report, snapshot grids, world, logs, Minecraft JAR,
or binaries out of the source repository.

Independent source audit: `python3 independent_actual.py /tmp/lamp-timing-model PRIVATE_REPORT PRIVATE_RUN_DIR`.
Root repeated 17 actual observations, 13,800 randomized supported model
observations and seven malformed/overflow/unobserved traces, plus final
raw closed margin. The observed early repower behavior cannot distinguish
internal recheck and cancellation; the native model chooses recheck.
