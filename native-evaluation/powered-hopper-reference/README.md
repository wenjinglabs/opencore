# Isolated direct-power hopper pause/resume

Original Rust event and typed-inventory model fitted to the controlled
official Java 1.21.8 dedicated-server reference, with no game source or
assets. Uses prior immutable [inventory API](../inventory-reference/README.md);
does not modify the previous [machine network experiment](../machine-network/README.md).

Only one isolated enabled east-facing hopper, one empty dry north-facing
single chest, one initial plain four-stone stack inserted externally while
frozen, and direct power from a neighboring temporary redstone block.
Typed slot order and atomic conserving transfers are unchanged. No powered
ordering among interacting hoppers, general redstone signal computation,
side/pull/filters, alternative items or stack counts, arbitrary block entities,
or Minecraft mod compatibility claim.

## Actual observed reference

[QA proof](../mc-headless/qa/POWERED-HOPPER.md).
Hopper (8,201,8), chest (9,201,8), stone floor beneath both, source
(7,201,8); controlled cleared 48-cubed margin. Game time frozen at 91.

- Initial insertion at global offset 0, hopper4/chest0/CD0.
- Global offset 1 (time 92): hopper3/chest1/CD8. Source placed at the
  same frozen time: enabled=false, unchanged inventory and cooldown.
- Locked phase offsets 0–10, cooldown 8 down to 0 at phase 8, then hold
  2 more exact ticks at CD0. Hopper3/chest1 unchanged throughout.
- Source removed at frozen time 102/global offset 11; enabled=true,
  CD0, no instantaneous move.
- Resume phase offsets 1/9/17 (global 12/20/28), one transfer each and
  cooldown reset8. Final drain global 28 (time 119). Stable inventory
  at resume offsets 18/19, cooldown7/6.
- After 20-tick sprint request and final freeze at 143: enabled=true,
  source absent, hopper empty/chest4/CD0. Restart final live time165,
  same settled state.

Both Rust full tick and exact active candidate reproduce 35 frozen live
observations including same-time state transitions, zero mismatches.
30 exact single-tick steps, two clean exits, 8,192 target block cells
and four typed block entities, 221,184 enclosing block cells audited
by QA and report cross-checked here. The actual stored cooldown and
live frozen cooldown are separately validated for both closed snapshots;
both equal zero in **this** run. The earlier two-hopper stored cooldown
discrepancy is not changed or dismissed. No native pending-cooldown
serialization/persistence is implemented.

## Exact active candidate invariant

One modeled authoritative tick always advances time by one. If positive,
decrement cooldown, regardless of direct power; attempt transfer only if
unpowered and resulting cooldown zero. A successful transfer resets8.
Frozen toggling changes enabled/source state only and recomputes activity,
not tick, inventory or cooldown. Extra synthetic toggles after insertion
can test the explicitly defined recurrence, not infer undocumented vanilla
behavior.

Active iff remaining cooldown > 0 **or** enabled and inventory nonempty.
A powered cooldown-zero hopper is a proven no-op, even with a nonempty
source. Skip its update body, but still advance authoritative time. On
unpowering recompute activity immediately, and next modeled tick attempts
transfer. No-op empty enabled node also skips. Full vs active compare all
observed slots/cooldown/power/clock every modeled tick.

Tests include 300,000 independent synthetic toggled ticks, conservation,
exact observed schedule and skipped visits, atomic rejected operations and
overflow. This one-node active test is a correctness experiment, not a
benchmark or claim of higher game FPS/memory/thermal efficiency. The
bounded network candidate previously rejected universal conversion;
density/device benchmarks needed before deployment.

## Reproduction

From this directory with local Rust and Python (no network):

    rustc --edition=2021 -O -Dwarnings --test powered_main.rs -o /tmp/power-tests
    /tmp/power-tests
    rustc --edition=2021 -O -Dwarnings powered_main.rs -o /tmp/power-model
    POWER_MODEL_BIN=/tmp/power-model python3 -m unittest discover -p 'test_*.py'

Use the separate private official QA report + snapshots:

    python3 verify_powered.py --model-bin /tmp/power-model --report <private-report> --snapshots <private-directory>

The verifier checks exact pinned server metadata and loopback settings,
fixed geometry, source controls, duplicate-time frozen toggle commands,
per-step clock brackets/phase offsets, typed inventory/count conservation,
model output, and closed snapshot hashes/complete cells/block entities.
The report is assumed obtained from independently recorded QA; metadata
and hashes alone cannot authenticate a server run. The raw official
report/world/JAR is not included. Captured native stdout cap assumes
trusted locally compiled predictor; never substitute untrusted binaries.
Synthetic Python tests exercise malformed types/clock/toggles, live
mismatch and independently classified stored cooldown mismatch.

Independent source oracles `independent_oracle.rs` (Rust 2021,
`-O -C overflow-checks=yes`) and `independent_actual.py PRIVATE_REPORT PRIVATE_RUN_DIR`.
Root repeated all 65,536 power schedules, 4,194,304 authoritative ticks,
557,056 toggles, 1,998,976 no-op skips, and the actual closed snapshot
comparison. No generic powered machine or pending cooldown persistence claim.
