# Ordinary piston pushing one stone: controlled typed motion reference

Original safe Rust state machine fitted to a controlled official Minecraft
Java 1.21.8 dedicated-server trace. No game source/assets, native runtime
or APK change. This is **one** ordinary nonsticky east-facing piston
with unobstructed single stone, one direct source power-on and subsequent
power-off after fully settled extension. No general push graph, collision
or entity movement, block limits, immovable blocks, sticky variants,
quasi-connectivity, redstone propagation/order, interrupted reversals,
repeated cycles, motion interpolation rendering, or Minecraft mod claims.

## Observed reference

[Independent QA proof](../mc-headless/qa/PISTON-TIMING.md).
High-air controlled geometry: source(7,201,8), piston base(8,201,8),
front(9,201,8), target(10,201,8). Initial base retracted, stone at front,
target air. Frozen time 89, insert direct redstone source at same frozen
time. Actual post-tick block-state tuples:

| Phase offset | Extension (base/front/target) | Retraction (base/front/target) |
|---|---|---|
| 0, frozen toggle | retracted/stone/air | extended/full head/stone |
| 1 | extended/moving/moving | moving/air/stone |
| 2 | extended/moving/moving | moving/air/stone |
| 3–5 | extended/full head/stone | retracted/air/stone |

Power-off at frozen time 94, does not instantly change these three
blocks. Retraction leaves the stone at target rather than pulling it.

Actual six moving block-entity observations, each queried twice during
its frozen sample. All moving blocks facing east, type normal. The
moving BE ID is minecraft:piston, facing tag is **byte** 5 (not int),
extending/source are byte booleans, progress is float exactly +0.0
at offset1 and +0.5 at offset2; QA checked explicit empty components.
Extension front source=true, moved full normal east-facing piston head
(short=false); extension target source=false, moved stone. Retraction
base extending=false/source=true, moved retracted east-facing piston
(extended=false). No moving BE at other observed positions; no resting
block entities in the final margin. Earlier partially typed run was
discarded as full proof because initial parser assumed facing int; fresh
run with strict byte tag and exact states independently passed.

Native predictor compares all 14 frozen live samples (initial, six
extension, six retraction, final at game time122), including both
same-time power transitions and six typed BE records; zero mismatches.
Both clean exits, saved target 8192 exact cells, actual restart settled
freeze at144; QA audited enclosing 221184 block cells and verified no
resting BEs. Native wrapper cross-checks the reported margin counts and
reads every target cell from both private hashed snapshots, not the whole
raw margin. Native code does not serialize pending motion. No pending
animation persistence or mechanism inference from eventual settled state.

## Model contract

Fixed stages Initial, ExtendPending, Extending(Start/Half), Extended,
RetractPending, Retracting(Start/Half), Done; a source toggle is separate
from advancing time. Subsequent authoritative ticks produce the observed
state transitions. Stable stages can wait; batch executes every tick
(up to4096 with prechecked absolute overflow), no skip or reduced tick
rate. Exact enum-backed block and moving payload representations, never
both duplicate or drop the single stone. Only first power-on and settled
power-off supported: redundant or interrupted power commands and any
new cycle after Done reject before state mutation. No dynamic allocation
in the model state, arbitrary coordinates, block graph or untrusted NBT
input. Model uses exact enum float labels 0.0 and 0.5 vs inferred motion
ordering; only post-tick observations tested. Native predictor emits
expected typed data, not claims it performed QA console/NBT reads. Wrapper
validates actual QA evidence envelope before comparing the typed payload.

Four Rust tests include exact typed transitions, 1024 alternative stable
wait durations and batch/single parity, atomic overflow/invalid power,
and strict CLI. Four Python tests generate synthetic report/snapshot
fixtures only, exercising malformed tags/booleans/progress/clock,
altered valid-shape movement state and corrupted/rehashed storage.
No FPS, memory, power, or ARM performance claim.

## Reproduction

From this directory, local Rust and Python only:

    rustc --edition=2021 -O -Dwarnings --test piston_main.rs -o /tmp/piston-tests
    /tmp/piston-tests
    rustc --edition=2021 -O -Dwarnings piston_main.rs -o /tmp/piston-model
    PISTON_MODEL_BIN=/tmp/piston-model python3 -m unittest discover -p 'test_*.py'

Strict actual wrapper requires the independently obtained private QA
report and snapshots:

    python3 verify_piston.py --model-bin /tmp/piston-model --report <report> --snapshots <directory>

Input limits and duplicate key rejection, pinned official server metadata,
loopback configuration, exact geometry, frozen source controls/step brackets,
typed moved block fields and exact float representation, complete final
snapshot hashes and cells. Report metadata alone does not authenticate a
server execution; preserve independent QA provenance. Native output cap
assumes a trusted locally compiled model binary; do not use untrusted
binaries. Raw actual report, worlds and JAR excluded.

Independent source scripts `independent_model.py MODEL_BIN`,
`independent_actual.py PRIVATE_REPORT PRIVATE_RUN_DIR` and
`independent_wrapper.py MODEL_BIN PRIVATE_REPORT PRIVATE_RUN_DIR`:
22,288 synthetic model observations across512 schedules, 18 invalid
requests, 34 hostile proof mutations and independently checked actual
typed moving-BE temporal states and saved final blocks. Root repeated
them on frozen source, no raw private inputs in repo.
