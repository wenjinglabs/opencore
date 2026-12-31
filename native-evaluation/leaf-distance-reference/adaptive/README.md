# Explicit adaptive persistent-leaf frontier experiment

Source-only original extension of pinned `../leaf.rs` (ab976bc5…),
not a change to the approved scan/frontier, actual server fixture, runtime,
launcher, Minecraft gameplay or APK. **Do not adopt as universal default.**
Sparse and stable existing frontier, purely dense full scan remain
independent baselines. Intended opportunity: an explicitly selected mixed
bulk→sparse workload avoids repeatedly marking virtually every cell after
large validated state changes, while still preserving exact per-tick model.
No actual MC source or assets. Model only known bounded six-neighbor
persistent-leaf distances with explicit unknown/unavailable no-transmission
barriers; not real generalized block scheduling, decay, chunks or mod claims.

## Exact lazy sentinel and dense fallback

Same shape/domain/old-state synchronous min-neighbor recurrence/atomic sorted
unique edit rules as parent [original model](../MODEL.md). `AdaptiveWorld`
uses the same private u8 cells and changed-value scratch + **two fixed
hierarchical Dirty bitsets**, same actual requested backing as prior frontier.
No new heap storage per tick/edit; extra fixed inline fields. `all=true`
means current bitset and summary empty; whole grid conservatively dirty
(no per-cell eager enumeration/marking). `pending()` reports N upper-bound
candidate cells when All, not exact leaf count or implied pending actual
Minecraft events. Constructor sets All once; first step full scan. The
benchmark warms that initial step outside timing for all paths; no startup
or memory claim about faster initialization.

`edit` validates entire sorted unique batch, exact expected raw state,
domain/bounds before mutation, counts **actual** changed values (not request
length), returns zero no-op with sentinel/frontier unchanged. After applying
valid changed values, if already All, don't mark. If actual changed count
crosses bulk threshold, clear old sparse bitset once/set All (safe superset
of old and newly dirty); otherwise mark edited leaf and adjacent leaves
as precise deduplicated frontier. No clock advancement or propagation in
edit. Tick overflow checked before any step change. Invalid edit/overflow
leaves authoritative state and frontier/sentinel unchanged.

`step` dense sequentially scans all cells when All or current pending
crosses density gate. Otherwise iterates exact sparse marked candidate bits.
Both compute from old states into scratch, counting actual changed leaves,
then apply staged values. If change count crosses next-All gate, **skip all
neighbor marks**, apply exact values, set empty bitset+All for next tick;
otherwise apply and seed precise changed-neighbor frontier. Clear old
frontier/swap next. A dense scan may evaluate *more* cells but can't change
behavior; unchanged neighborhood remains stable. Empty sparse frontier
fast-return still increments clock exactly one (including near u64MAX);
zero visits/changes, no tick skipped. Extra all-sentinel work can regress
when sparse work would have sufficed; deliberately measured. No selection
by elapsed clock feedback or implicit runtime policy migration.

Two explicit static policy experiments over N cells (integer thresholds
minimum64 each, actual change/pending count, ceil values):

| Policy | validated bulk edit changed | pending dense scan | changed next All |
|---|---:|---:|---:|
|Conservative|ceil(N/4)|ceil(3N/4)|ceil(N/2)|
|Aggressive|ceil(N/8)|ceil(N/2)|ceil(N/4)|

Conservative 3N/4 computed `N - N/4` (safe even for public helper usizeMAX).
No default selection; aliases C/A in results. `AdaptiveStep` reports base step
counts, used_dense, input_all, next_all. Explicit settings retained for
measurement; threshold choices not claimed device-optimal. All remains a
conservative work-set sentinel, never a state approximation or permission to
treat missing as air. Dense scan preserves actual same-time synchronization,
not in-place propagation or changed neighbor schedule order.

## Correctness / actual pinned trace

`prepare.py` hashes parent leaf source, tests, six exact prior authored
workloads, pinned actual aggregate and verifier; appends extension in a
fresh generated dir, no parent/frozen source modifications. **9 Rust tests
pass** (4 new +5 pinned), validating All initial/convergence, threshold−1/
exact dense gates and public usizeMAX arithmetic, actual changed-count
threshold, no-op and atomic invalid/stale/duplicate/domain edits under All,
nearMAX refused step, mixed whole-grid/sparse restates, thin/max dimensions,
independent full grid recurrence on every tick, exact next sparse set or
All+empty bitset, same backing. Independent review on final core confirmed
4,050 full-grid ticks and 22,166,200 exact cells across scan/frontier/C/A,
941,827 atomic edits, 1,001 refusals, precise usizeMAX thresholds and 1,024
empty idle nearMAX calls then checked refusal, source approved.

Four-path `line.rs` compares complete local model row at each offset; actual
parent pinned `../results/vanilla-line.json` SHA256
`57a335476c2f72b8533ee4f89e88eafa79dc483ddf4d757c4c8fb85ae0b93243`,
parent `verify_line.py` verifies exact schema/server pin and observed values;
**all 31 rows / 217 distance values exact**, generated `model-line.csv`
byte-identical to original model. Initial, add0..9, remove0..19, root actual
closed region audit221184 cells recorded, not re-run as part of this study.
Independent audit of actual report by reviewer separate. This is single known
seven-persistent-leaf line with one controlled log add/remove in actual
vanilla 1.21.8, dedicated no-player headless, randomTickSpeed=0; no general
vanilla tree, scheduling/cross-chunk loading, mod or pending persistence.

## Host benchmark (source-only)

First six authored workloads byte-for-byte original pinned `../workload.rs`;
compared in the same **new** paired four-way runs, not cross-run ratios.
Their existing scan/frontier visited/evaluated/change/digest work exact same
as archived parent. Extra two synthetic stress plans: medium re-state
32768-cell grid, repeated actual edit counts at 1/16,1/8,1/4,1/2 grid with2
steps after each (mixed density), and bulk→sparse grid (all leaf distances
restate every third phase then single log add/remove,8 steps after each).
These raw arbitrary restates are not asserted actual gameplay. Independent
coordinate-loop oracle for new plans; every timed step exact expected
changed count and every phase complete state+clock/digest checked outside
phase timings. Initialization warm first step excluded for all paths, same
source and expected arrays. Edit/step CPU and wall separately timed, 12
balanced four-way groups per case/CPU (each path each position3, each pair
relative order6 each), **768 rows /192 groups**, 32 requested allocation
rows. Shared Linux x86_64 Xeon Platinum 8573C Dot host, Rust1.97 LLVM22.1.6,
`-O -C overflow-checks=yes`, pinned CPU5 and8 logical affinities, no frequency
isolation. Final runs exact frozen source3db3fc22… after public threshold
overflow fix and one-tick empty-frontier return; exploratory earlier code
not used for final numbers. ARM64 object compiled only, no actual device
execution. Negative/timing tails retained. `summary.json` paired median
percentage, wins/ties, worst pairs, absolute medians and nearest-rank
P95 of12=max. Same consumer/state work, no frame-time or power claim.

### Work counts

| Synthetic case | base frontier visited | Conservative visited / dense ticks | Aggressive visited / dense ticks |
|---|---:|---:|---:|
|tiny line|560|560 / 0|560 / 0|
|sparse line65536|224|224 / 0|224 / 0|
|sparse clusters262144|168|168 / 0|168 / 0|
|stable dense idle65536|0|0 / 0|0 / 0|
|dense log sources32768|887766|887766 / 0|1405440 / 30|
|dense restate32768|524283|524288 /16|524288 /16|
|medium restate32768|757932|765360 /23|765360 /23|
|bulk→sparse32768|918956|918984 /28|918984 /28|

C and A identical sparse work for all sparse cases; idle tick counts still
96 each, tiny320, line128, clusters96. Work superset only dense. A dense-log
case over-triggers All (30 additional dense scans, **+58.31%** visits vs
original frontier), C no triggering. Full-density restate both16 dense ticks
from sentinel, every edited batch All. Bulk→sparse both28 dense ticks,
24 next-All ticks and4 edit phases ending All, then clears sentinel and
returns to precise sparse. Medium C23 dense (22 input All); A23 dense
(23 input All), both11 edit phases All; no forced false precision claim.

### Paired total edit+step host CPU changes (CPU5 / CPU8)

Negative lower. C/A versus prior frontier and full scan in same groups.

| Case | C vs frontier | A vs frontier | C vs scan | A vs scan |
|---|---:|---:|---:|---:|
|tiny|+2.40% / +1.14%|+2.04% / +0.71%|−17.31% / −17.05%|−16.58% / −16.56%|
|sparse line|−6.19% / +3.84%|−3.70% / +0.51%|−99.80% / −99.79%|−99.83% / −99.79%|
|sparse clusters|+9.57% / −5.54%|−0.18% / −4.82%|−99.93% / −99.93%|−99.94% / −99.93%|
|stable idle|−1.49% / +6.66%|−19.46% / −6.70%|−99.996% / −99.997%|−99.996% / −99.997%|
|dense log sources|+2.37% / −3.68%|+1.22% / +3.36%|−44.50% / −45.75%|−40.88% / −41.15%|
|dense restate|−54.65% / −50.95%|−55.38% / −50.67%|+1.27% / +13.00%|+2.68% / +5.69%|
|medium restate|−52.92% / −52.53%|−54.48% / −51.73%|+12.62% / +4.88%|+7.55% / +3.76%|
|bulk→sparse|−46.19% / −50.19%|−50.32% / −50.88%|−65.65% / −67.26%|−66.93% / −66.32%|

Dense re-state both 12/12 wins each CPU vs original frontier. C median total
16.99/18.59 ms vs38.52/37.52 ms frontier, scan16.48/18.01 ms; A16.96/17.99
ms. Avoided repeated marks and sparse traversal, but still not reliable
advantage over pure sequential scan. Medium both all24 wins vs frontier,
but scan still often faster. Bulk→sparse both24/24 wins vs both baselines;
C total 23.88/22.61 ms, A22.29/22.45 ms vs frontier44.66/46.05 and
scan72.54/67.43 ms over96 ticks. This is credible **synthetic mixed
workload** gain from avoiding dense marks while recovering sparse frontier.
No game throughput extrapolation. A aggressive triggers more dense work on
log source case (+1.22/+3.36% vs existing frontier); C same visit work as
old but still host timing mixed. Preserve conservative thresholds only as
explicit mixed candidate; not universally faster or proven best.

**Sparse regression rejection:** even though visits exactly unchanged,
new policy bookkeeping/branch/measurement overhead and noisy host timings
lead to tiny line +1–2.4% across both CPUs, sparse line positive median
for CPU8, clusters C +9.57% CPU5 and some large adverse tails. A's tiny
CPU5 worst +3010.74%, sparse clusters CPU5 +3105.03% in this shared host;
C sparse line CPU8 worst +2927.61%. Absolute sparse phases are microseconds,
not reason to ignore regressions or claim universal overhead-free. The
empty fast path still counts every tick and helps some idle groups but
not all. **Do not replace existing sparse implementation or dense scan
with this policy globally.** Use explicit chosen workload only after
same-device measurements, or continue fixed known sparse/dense. This
study rejects default adaptive dispatch on current evidence. Full raw
negative results preserved, no selection based on dropping outliers.

### Memory

32 actual requested allocator paths separately, no timing. Exact fixed
backing old scan `2*N`; old frontier and both adaptive `2*N+16*(ceil(N/64)+
ceil(ceil(N/64)/64))` B; old and new adaptive no extra requested heap relative
to frontier. Six initial vector allocations (scan two), zero edit/step
alloc/realloc in measured runs, zero net requested after drop. Caller
input/expected/fixture outside tracked memory; inline threshold+bool fields,
stack/top words/allocator internal overhead not captured. Not RSS or OOM
proof. Max retained 590848 B vs scan524288 (+66560 B /12.7%), same as
original frontier; sentinel avoids work, not allocating less memory.
Tiny grid 50B vs18B scan, other32768=73856/65536B, 65536=147712/131072B.
None of these are real Minecraft chunk/process memory measurements.

## Reproduce (from this directory)

`RUSTC` points at Rust compiler with Android aarch64 std. Parent sources and
actual aggregate exact pinned; new temp output each invocation.

```sh
D=$(mktemp -d)
python3 prepare.py "$D/generated"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --test "$D/generated/leaf.rs" -o "$D/test"
"$D/test"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes "$D/generated/line.rs" -o "$D/line"
"$D/line" > results/model-line.csv
python3 ../verify_line.py "$D/line" > results/line-verification.json
cmp results/model-line.csv ../results/model-line.csv
"$RUSTC" --edition=2024 -O -C overflow-checks=yes "$D/generated/probe.rs" -o "$D/probe"
taskset -c 5 "$D/probe" > results/host5.csv
taskset -c 8 "$D/probe" > results/host8.csv
"$RUSTC" --edition=2024 -O -C overflow-checks=yes "$D/generated/alloc_probe.rs" -o "$D/alloc"
taskset -c 7 "$D/alloc" > results/alloc.csv
python3 summarize.py
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --emit=obj "$D/generated/probe.rs" -o "$D/probe-arm64.o"
sha256sum -c results/source-inputs.sha256
```

No actual game data in generated source. CPU affinities only logical cores
on one shared host; no physical ARM execution or first/last frame-time claim.
