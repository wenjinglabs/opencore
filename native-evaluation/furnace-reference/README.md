# Isolated furnace counter and recipe reference (source-only)

Original bounded Rust model fitted to an actual controlled official Minecraft
Java 1.21.8 dedicated-server result, without reading implementation source.
No Java or game assets are included; this is a headless behavior experiment,
not yet part of the phone APK or the native world runtime.

Geometry: single north-facing furnace at (8,201,8), on stone at (8,200,8),
otherwise isolated cleared air. Only a one-shot external frozen insertion
into fixed typed unit slots is supported: one cobblestone in input, one coal
in fuel, no preexisting output. Distinct item identities are local to this
model; prior generic inventory IDs/schema unchanged. No heap allocation per
furnace state, no arbitrary stacks, recipe/mod execution, blocked outputs,
automation, XP, alternative fuels, interruptions, or partially cooked imports.

## Observed behavior and exact comparison

QA evidence: [actual furnace fixture](../mc-headless/qa/FURNACE-TIMING.md).

- Initial frozen gametime 90: empty, unlit, all four counters zero; frozen
  insertion sets cooking total to 200 and leaves spent/fuel counters zero.
- At offset 1 coal is consumed, fuel remaining and total both 1600,
  cooking spent=1, lit=true. At sampled offsets 65/129/193/198/199, spent
  equals offset, fuel remaining=1601-offset.
- At offset 199 spent=199 and fuel remaining=1402; at offset 200
  cobblestone is replaced with one stone output, spent resets to 0,
  fuel remaining=1401; lit remains true. Offsets 201/202 retain output.
- After unfreeze and derived sprint request 1419, actual final frozen
  gametime 1713 is unlit, output=1, spent=0, cook total=200,
  fuel remaining=0, fuel total=1600. Clean restart freezes at 1735,
  exact same settled typed contents and counters.

Model increments one discrete tick per iteration, even for batched observations;
it decrements remaining positive fuel, consumes the single coal when first
starting, advances cooking if lit/input exists, replaces input with output
exactly at the fitted threshold, and keeps consuming remaining fuel after
completion. One cobblestone becomes one stone, fuel is separately consumed.
All invalid batch counts/overflows/reinsertions reject before mutation.
Between actual sampled points this is a modeled interpolation, not an observed
server trace; actual fuel burnout tick is not directly measured. The model
does not establish the internal mechanism of the official implementation.

Independent Rust vs actual report: 12 frozen temporal observations (initial,
10 offsets, settled final), 9 sampled step commands, zero mismatches;
restart settled state matches. Both clean exits, 8,192 exact saved block
cells and two typed block entities; QA's enclosing 221,184 block audit
cross-checked via its aggregate, not re-read by this wrapper. Actual
counter names and NBT short tags verified. Snapshot hashes bind local
private fixtures. Only final state persistence in the actual server is
tested, **no** pending cook/fuel serialization in the native model.
No FPS, memory, ARM64, or generalized compatibility claim.

## Reproduction

Compile from this folder with a local Rust compiler (no dependencies):

    rustc --edition=2021 -Dwarnings --test furnace_main.rs -o /tmp/furnace-tests
    /tmp/furnace-tests
    rustc --edition=2021 -Dwarnings -O furnace_main.rs -o /tmp/furnace-model
    FURNACE_MODEL_BIN=/tmp/furnace-model python3 -m unittest discover -p 'test_*.py'

Tests cover every modeled tick through 4096 against an independent closed
form, batched-vs-single parity, atomic overflow/rejection, and strict local
TSV protocol. Python tests synthesize fixture bytes (not actual reference
evidence), check valid protocol and hostile types, clock, topology and hash.

Use independently produced, private QA reference report and snapshots:

    python3 verify_furnace.py --model-bin /tmp/furnace-model --report <private-report> --snapshots <private-directory>

Input JSON is bounded and rejects duplicate fields. The verifier checks
typed slots, exact pinned official reference metadata and geometry, frozen
step commands and clock brackets, registered short counters, and both
closed snapshot hashes and all cells. It expects specifically this fixture
and exact sampled offsets, not arbitrary worlds. The trusted locally
compiled native executable's captured stdout is size-checked; do not
substitute untrusted binaries. The wrapper cannot authenticate a report
as actually produced by a server; preserve independent QA run provenance.
Raw reference reports/worlds/JARs are not included or published.

Independent reproducible source scripts `independent_model.py MODEL_BIN`,
`independent_actual.py PRIVATE_REPORT PRIVATE_RUN_DIR` and
`independent_wrapper.py MODEL_BIN PRIVATE_REPORT PRIVATE_RUN_DIR` cover
21,504 synthetic model observations, actual sampled timeline and settled
storage, and 30 hostile proof mutations. Root repeated them against the
frozen source; no raw private input is included.
