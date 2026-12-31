# Bounded inventory transactions and one observed hopper timing subset

Original Rust source-only experiment; no game implementation copied or APK
integration. Stable declared u16 item codes: Stone=1, Dirt=2 (stack limit64),
Test16=3 (limit16), Test1=4 (limit1). The last two are synthetic test items.
These are not Minecraft's complete item registry or a mod-local/global ID
mapping. No components/NBT aggregation, durability, slot filters, sided IO,
recipe behavior, or broader inventory compatibility.

Trusted compile-time slot count 1..64; inline fixed slots, no heap allocation
during ordinary transactions. Each Stack has a checked positive count within
its declared limit. Source/destination room and expected item/count are
validated before mutation. Exact bulk insert merges existing matching stacks
in ascending slot order, then uses empty slots ascending; extraction uses
matching slots ascending. Transfer from a specific source slot moves the
entire requested amount or none. Full target, mismatch, invalid slot, zero
amount, insufficient count and excessive amounts reject before writing. Sum
bounds are at most64×64=4096, so no amount-dependent integer overflow.
Safe exclusive mutable references prevent aliasing source and destination.
Logical atomicity is single-threaded; no durability or concurrent isolation
claim. Explicit slot replacement is an external fixture edit, not a
conserving transfer.

The Scanned mode iterates slots. Masked tracks a bounded u64 occupancy mask
and iterates set/clear bits, preserving ascending order and exact policy.
The mask is updated with every slot mutation. Mode is sealed to these two
implementations. Additional mask bytes and dense-case overhead matter;
neither mode is automatically selected for production.

## Tests

    rustc --edition=2024 --test -C opt-level=2 -C overflow-checks=yes hopper_main.rs -o /tmp/hopper-reference-tests
    /tmp/hopper-reference-tests
    rustc --edition=2024 -C opt-level=3 hopper_main.rs -o /tmp/hopper-reference-model
    python3 test_hopper_reference.py /tmp/hopper-reference-model

Eight Rust tests pass, including 80,000 mixed insert/extract operations
against an independent one-item-at-a-time clone oracle over slot counts1/5/27/64,
10,000 random exact transfer transactions checked against that oracle with
per-item conservation, stack/slot/ID bounds, deterministic merge order,
full/mismatch atomicity, observed hopper cadence and checked tick overflow.
Independent review checked 400,000 mixed operations, including cross-inventory
transfers and 243,543 no-change rejects, exact slot order/room/total/mask-first
across several sizes and all u16 IDs. Four Python tests validate strict
typed item/count lists, frozen controls, source insertion, one-tick clock
brackets, model cooldown mismatch, saved hash and block-entity identity.

## Observed single hopper subset

Authorized official Minecraft Java 1.21.8 fixture
([QA protocol and aggregate evidence](../mc-headless/qa/HOPPER-TIMING.md)):
one enabled east-facing hopper at (8,201,8) feeding one isolated single
north-facing chest at (9,201,8); two stone floor supports, clear audited
48³ margin. Target section (0,192,0). Initially empty hopper/chest,
transfer cooldown0, frozen gametime90. External same-tick command inserts
four plain stone into hopper slot0.

The observed subset transfers one item when cooldown is zero (decrement a
positive cooldown first), then resets cooldown to8 on success. After the
last source item, cooldown drains to0 without further movement.
No claim about powered hoppers, side/external input, other hoppers,
filters, multiple stacks, block-specific scheduling, insertion components,
entity pickup, or general transfer order in Minecraft. The generic
inventory transaction policy is independently defined, not inferred
from this single-stack fixture.

The original model uses the same bounded inventory API and compares both
scan and mask variants. Its only externally allowed fixture edit is one
four-item insertion into the empty hopper. Unsupported repeated insertion
or pre-insertion step rejects. On each step, validate next tick arithmetic,
decrement cooldown and perform a validated transfer if applicable, then
commit clock/cooldown. The fixture has destination room by design; generic
inventory full/mismatch error handling is tested separately.

    python3 verify_hopper.py --model-bin /tmp/hopper-reference-model --report /path/to/private-report.json --snapshots /path/to/private-run

Wrapper requires strict official pinned jar, scope and exact controlled
geometry, frozen command/barrier and pre/post gametime checks, exact step
responses, complementary content/control predicates, typed plain stone
slot/count lists and conservation. Native outputs from both search modes
must match all 29 observations. The wrapper checks the actual complete
saved block states and exactly two typed block entities per snapshot
(hopper empty with cooldown0, chest slot0 stone4 and no cooldown), exact
snapshot hashes and audited clear margin via the official aggregate.
It does not itself execute the server or authenticate arbitrary reports.

### Actual result

Real official server initial gametime90, last frozen observation117.
Transfer offsets 1,9,17,25; each successful transfer leaves cooldown8,
between transfers cooldown decreases; drained at offset25, then stable
through27 with cooldown7/6 at offsets26/27. Both model variants match all
29 exact typed contents/cooldown observations, zero state mismatches.
After unfreeze the actual final predicate is H0/C4/CD0. Twenty additional
native model steps confirm that stable state; these are not compared to
unobserved intermediate actual ticks. Actual clean restart confirms
chest4 persisted, hopper empty/CD0.

Two actual closed snapshots: 8,192 complete target block cells and four
typed block entities matched, QA audited margin 221,184 block cells and
both exact snapshot hashes. This proves only final observed stored
inventory state, not native inventory serialization or pending cooldown
persistence, nor generalized hopper timing.

No game files, raw reports or snapshot grids, worlds, logs, JARs or
executable binaries belong in the source repository.

## Host scan vs occupancy-mask transaction benchmark

    rustc --edition=2024 -C opt-level=3 -C codegen-units=1 host_probe.rs -o /tmp/inventory-host
    taskset -c 2 /tmp/inventory-host > /tmp/inventory-host.csv
    getconf CLK_TCK

Raw AB/BA pairs and summary under results/. Same deterministic bounded
operation sequences, exact expected statuses and final inventory digests;
independent transaction-oracle tests above prove all slot-level results.
Inventory receivers black-boxed to avoid hoisted invariant queries. Twelve
paired groups, long repeated batches; host wall time and coarse thread
CPU ticks (Linux proc, 100 ticks/sec). Measured inline struct bytes
(no heap for this bounded implementation), not process RSS or phone memory.

| synthetic transaction workload | mask paired wall | mask paired CPU ticks | wins | Scan → Mask bytes |
|---|---:|---:|---:|---:|
| repeated 5-slot hopper → sparse27-slot target transfer | −67.3% | −63.1% | 12/12 |128→152|
| sparse64 insert/extract/query | −92.6% | −91.9% |12/12|256→264|
| mixed/dense54 | +76.2% | +63.8% |0/12|216→224|
| full27 no room | +78.8% | +81.7% |0/12|108→120|
| sparse5 | +17.1% | +18.3% |1/12|20→32|

The occupancy mask strongly reduces slot scanning in the two measured
sparse/transfer workloads. However, tiny inventories or full/dense ones
regress substantially and the mask adds inline storage. **Reject universal
mask conversion**; keep scan as safe baseline and retain mask as a
workload-specific candidate for later measured dispatch. The isolated
synthetic hopper transaction loop is not whole-hopper/server performance,
nor a phone FPS or energy measurement. No automatic engine policy changed.

Independent source tests: `independent_oracle.rs` with Rust 2024,
`-O -C overflow-checks=yes`, verifies 400,000 exact mixed inventory
operations and unchanged rejected transactions; `python3 independent_actual.py
PRIVATE_REPORT PRIVATE_RUN_DIR` checks actual frozen hopper timeline,
SHA-linked target states and final closed raw block entities. No raw inputs
are committed; no general sided transfer or arbitrary Minecraft items claim.
