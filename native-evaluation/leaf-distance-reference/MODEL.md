# Original bounded persistent-leaf distance model and sparse frontier

**Controlled reference only.** This source-only original model captures a
narrow observed distance update on the actual pinned vanilla seven-leaf
line (one log, persistent dry leaves, randomTickSpeed=0, dedicated server,
no players/rendering). It is not Mojang's source, general block-update
scheduler, leaf decay algorithm, random ticks, full state registry, world
import, redstone, mod compatibility, game engine, production APK or real
mobile performance result. Raw private game sections/logs not included.
The root-owned actual aggregate is `results/vanilla-line.json`; no actual
file modified by model. The frontier algorithms operate on authored compact
synthetic grids. Existing other code/defaults untouched.

## Original synchronous bounded rule

`Shape::new(w,h,d)` axes1..64, max64³=262,144 cells. Exact signed reference
fixture placement is in the actual report/runner; this model uses local
nonnegative indexes x-fastest/z-next/y-last, no row wrap, no diagonals.
Raw cell values compact u8: AIR0, persistent LEAF distances1..7, LOG8,
BARRIER9, UNKNOWN10 (explicit unavailable). No other raw codes accepted.
Known nonleaf/unknown/exterior do not transmit *in this closed synthetic
model*. Unknown is never rewritten to air or treated as actual Minecraft
occupancy/authorization or a general boundary rule. Actual comparison
requires root verified known surrounding control geometry separately;
our model has no on-demand section loading or unknown-world authority.

At one `step()`, each leaf computes from **old** six face neighbors:
minimum of 7, 1 if neighbor log and neighbor leaf distance+1 capped at7.
Compute all changed values, then apply all simultaneously, never propagate
in-place in the same tick. Other cells unchanged. Every successful `step`
increments one exact tick even if zero visits; checked u64 overflow refusal
before mutation. This recurrence is original and empirically matches the
controlled line, not proof of general actual scheduler implementation.

`World<false>` full scan evaluates leaves over every raw cell; common u8
scratch length N (0 sentinel) records changed leaf values. Apply scratch
only after compute finished. `World<true>` sparse frontier has the same
cells/scratch plus two exact dedup bitsets (current/next), summary words
and top bit sketch. One bit/cell, max4096 data u64 and64 summary u64 per
frontier, top u64. `mark` sets bit once; top/summary identify nonempty words;
indices traverse only marked bits, no growing dirty-event queues, duplicate
work, unsafe, or full grid clear. Initialize all leaf cells marked for arbitrary
initial legal configuration. Compute only currently dirty leaves; apply
changed cells in second pass, mark their leaf neighbors for next tick;
clear exactly old frontier words/summary and swap. A leaf depending on an
unchanged neighborhood needs no recompute (one-step local deterministic
function); an edited cell and each adjacent leaf are marked after all edits.
An already-pending leaf turned nonleaf may be visited but not evaluated.
Distance-only changes never alter leaf membership. Marked bits deduplicate
multiple changed neighbors, including across coordinate boundaries. No
skipped ticks; idle frontier avoids revisiting a proven unchanged state.

`World::edit` requires sorted unique indexes, exact expected actual values,
valid raw domain and bounds; validates entire batch before any mutation,
reject duplicates/unsorted/length/current/state/refusal atomically. Changes
apply together then seed frontier; no propagation/tick in edit. Same-value
no-op leaves state/dirty untouched. Edit can explicitly insert/remove log,
leaf, barrier, air or unknown in model; arbitrary raw leaf distances in
synthetic stress are not asserted as actual normal gameplay transitions.
No world chunk/mesh/save integration or implied dirty-save acknowledgment.
`cells()` borrowed immutable, `pending()` count, `backing()` actual retained
Vec capacity, `Step{tick,visited,evaluated,changed,pending_next}` records
exact work. No runtime allocation in step/edit; fixed exact-capacity
requested Vec backing, fallible construction. Stack/top words/inline structs,
caller arrays, allocator internal rounding, RSS/PSS/OOM excluded.

## Actual controlled fixture comparison

`verify_line.py` strictly validates pinned aggregate SHA-256
`57a335476c2f72b8533ee4f89e88eafa79dc483ddf4d757c4c8fb85ae0b93243`,
server SHA1 `6bce4ef400e4efaa63a13d5e6f6b500be969ef81`, exact schema,
scope, version, two exits0 and closed region audit counts. Independent
review verified actual 31 frozen rows, including 465 markers, 28 one-tick
ACKs and two same-time edits. Root actual checks separately observed
110,592 control cells before/after clean restart, exactly seven persistent
dry leaves final distance7. Our verifier does not re-run Java, inspect raw
world or prove pending-event persistence. `line.rs` emits model predictions
from local single line; asserts both scan and frontier exact complete model
state at every observation. Compare **all 31 rows / 217 distance values**,
initial, add0..9, remove0..19, no omitted ticks or interpolation.

| Offset | log added distances | log removed distances |
|---:|---|---|
|0|7,7,7,7,7,7,7|1,2,3,4,5,6,7|
|1|1,7,7,7,7,7,7|3,2,3,4,5,6,7|
|2|1,2,7,7,7,7,7|3,4,3,4,5,6,7|
|3|1,2,3,7,7,7,7|5,4,5,4,5,6,7|
|4|1,2,3,4,7,7,7|5,6,5,6,5,6,7|
|5|1,2,3,4,5,7,7|7,6,7,6,7,6,7|
|6|1,2,3,4,5,6,7|7,7,7,7,7,7,7|
|7..end|stable|stable|

Actual line was constructed across section/chunk seam (root reference); exact
values matched, but local model does not implement Minecraft's seam loading.
Narrow final persistence is actual settled control only; no pending event
save compatibility claim. `results/model-line.csv` and
`results/line-verification.json` contain no raw vanilla material.

## Correctness and performance study

Five Rust test groups pass: actual-shaped line add/remove alternating wave,
no wrap/diagonal/unknown/barrier, sorted unique exact expected edit refusal,
nearMAX tick atomicity, hierarchical bitset boundaries/duplicates (incl
262144 cells), independent 3D coordinate-loop full recurrence on mixed random
raw states/edits and all cells every tick for thin/max grids. Independent
review confirmed another 4,050 full-grid synchronous ticks, 22,166,200 exact
cells, 38,625 raw edits, 1,000 stale/nearMAX refusal cases, exact fixed
backing; all pass. This is original model fidelity, not actual arbitrary
vanilla layouts/timing proof.

Host benchmark six deterministic **synthetic** cases, same independent
coordinate-loop model and exact per-tick changed counts; every phase final
full state matched outside timed phases, same digest, edit counts and tick
count. Warm one initial step outside timed phases to initialize consistent
frontier. Independent recurrence/source input generation outside timing.
Edit and step groups timed separately using `CLOCK_THREAD_CPUTIME_ID` and
wall. Linux x86_64 Intel Xeon Platinum 8573C shared Dot cloud, Rust1.97.0,
LLVM22.1.6, `-O -C overflow-checks=yes`, CPU5 and8 logical affinity. 12
alternating AB/BA pairs per case/CPU, **288 timing rows / 144 pairs**.
Source/fixture cells/digest in exact matched raw fields, negative results
retained. Independent raw review recomputed all 288 rows/144 pairs, 72
CPU/wall phase statistics and 12 allocation counts; separately rebuilt
allocation CSV byte-identical, zero timed allocation/reallocation. Paired median percent (not ratio of medians); absolute medians
and P95 nearest rank=max12 in `summary.json`. ARM64 probe object compiled
only; no physical ARM execution, game frame time or power measurements.

### Measured work and CPU (frontier vs full scan)

| Case | grid cells | timed ticks | scan visited / frontier visited | total paired CPU5 / CPU8 |
|---|---:|---:|---:|---:|
|tiny line|9|320|2880 / 560|−20.65% / −20.11%|
|single sparse line|65536|128|8388608 / 224|−99.88% / −99.86%|
|64 separated sparse clusters|262144|96|25165824 / 168|−99.95% / −99.95%|
|stable dense idle|65536|96|6291456 / 0|−99.996% / −99.995%|
|dense toggled log sources|32768|96|3145728 / 887766|−50.17% / −47.32%|
|dense arbitrary re-state|32768|16|524288 / 524283|+104.84% / +122.93%|

Sparse and stable wins vs deliberately scanning **entire synthetic grid**
for unrelated/unchanged cells; not baseline real Minecraft scheduler. Every
successful tick still counted. Stable idle no visits, no changes; exact clock
advances96. Single sparse line 16 log toggles, 144 changed leaf values;
64 clusters scenario 64 separate seven-leaf lines, one active log per phase
and every other phase removed (12 edits,108 changes), peak pending4; no
artificial per-cell update dropped. Sparse line total median CPU19.05/20.04 µs
vs full scan16.22/14.46 ms for 128 ticks; clusters21.03/24.46 µs vs45.70/44.24
ms for96 ticks. Host numbers synthetic, extreme ratio because full scan
visits every cell even when only seven active leaves. Tiny line reduced
median from42.15/41.96 to33.55/33.63 µs over320 ticks and 40 edits, adverse
tails +22.89/+208.58% (no universal tiny case win). Sparse, idle, dense logs
12/12 wins both affinities.

Dense log source toggling512 positions per phase, 6144 edits,603618 changes,
peak pending16383 and frontier visited887766 vs scan3145728; total median
35.05/35.25 ms vs68.44/68.72 ms (96 ticks/12 edit batches); edit marking
itself slower +364.88/+390.44%, offset by step −50.34/−47.50%. Dense
arbitrary re-state 262144 edits requests/224696 actual changes across eight
batches,16 ticks; nearly every cell dirty, exact same419525 changed distances.
Frontier pays dedup/neighbor staging and iteration: edit +397.57/+469.74%,
step +82.87/+93.44%, total +104.84/+122.93%, **zero of24 paired wins**;
34.26/37.66 ms versus scan17.05/17.38 ms. This is intentional synthetic
stress (not common vanilla event). Preserve this adverse regime and keep
full scan baseline. Explicit sparsity-aware scheduling only where actual
future locality and memory budget justify; don't blindly substitute a
frontier everywhere. Potential future dense fallback requires its own
exact correctness and measured gate, not implemented/default here.

### Requested backing (separate allocator probe)

Every run uses fixed `2*N` raw+scratch plus frontier bitsets if opted in
`16*(ceil(N/64)+ceil(ceil(N/64)/64))` requested bytes. Includes heap only,
frontier top/count inline and stack excluded. Caller fixture, source registry
and other memory not tracked. All 12 allocator runs exact actual retained
requested bytes below, **zero edit/tick allocations/reallocations**, zero
tracked live bytes after drop. No peak process memory or actual Android claim.

| grid cells | full scan B | frontier B |
|---:|---:|---:|
|9|18|50|
|32768|65536|73856|
|65536|131072|147712|
|262144|524288|590848|

Max extra 66,560 B (12.70% of scan) plus small inline metadata; bounded and
independent of dirty mark frequency. Tiny fixed metadata cost disproportionate.
Stable idle skips all neighbor recomputes but still retains full frontier
and scratch; don't claim memory savings over scan. No automatic mode change.

## Reproduce (with Rust compiler supporting Android std)

From this directory, set `RUSTC`. No generated artifacts committed.

```sh
D=$(mktemp -d)
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --test leaf.rs -o "$D/test"
"$D/test"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes line.rs -o "$D/line"
"$D/line" > results/model-line.csv
python3 verify_line.py "$D/line" > results/line-verification.json
"$RUSTC" --edition=2024 -O -C overflow-checks=yes probe.rs -o "$D/probe"
taskset -c 5 "$D/probe" > results/host5.csv
taskset -c 8 "$D/probe" > results/host8.csv
"$RUSTC" --edition=2024 -O -C overflow-checks=yes alloc_probe.rs -o "$D/alloc"
taskset -c 7 "$D/alloc" > results/alloc.csv
python3 summarize.py
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --emit=obj probe.rs -o "$D/probe-arm64.o"
sha256sum -c results/source-inputs.sha256
```

Use available affinity IDs elsewhere; no frequency isolation. Raw timing,
allocation, pinned observed aggregate, generated model rows and exact
verification summary included, no game binary/assets or raw world state.
