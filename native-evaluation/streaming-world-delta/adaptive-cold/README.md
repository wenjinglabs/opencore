# Explicit cold-boundary SWD1 representation selection

**Retain the existing flat default. Optional experiment only.** This original
source-only study composes the pinned, already tested flat prepared delta and
mutable section-grouped experiment. Neither prior implementation, the live
streaming bridge, world-slot format, nor any APK changes. It does not save a
world, reclaim a process RSS budget, or run Minecraft. All inputs are authored
signed-section test data. ARM64 is compilation only, with host timings below.

## Contract and decision

`AdaptiveDelta` exposes equivalent exact `get`, `prepare_edit`, `edit`,
`materialize`, `encode` and empty release. There is no switch inside read, edit,
prepare, commit or encode. The caller explicitly consumes the delta at a safe
cold boundary via `select_at_boundary(policy, caller_reserved) -> (Self,
BoundaryReport)`. The consuming interface precludes an outstanding exclusively
borrowed prepared edit. The caller is responsible for scheduling this safe
boundary; the selector does not attest disk save, durability, or lifecycle.

The default experiment policy uses independent density and capacity gates:

* Flat→grouped only if edits / distinct nonempty sections **≥8**.
* Grouped→flat only if edits / distinct nonempty sections **≤4**. A grouped
  empty state may return to empty flat only if actual backing decreases enough.
* On an eligible transition, the minimal requested target capacity must save
  **at least 25%** versus the current retained capacity (not logical entry
  count); saving must still hold with actual allocated target capacities.
  The current representation stays exactly unchanged on gate/no gain/refusal.
* Parameters must be finite integer domain `1<=enter<=4096`, `0<=exit<enter`,
  `1<=gain_percent<=99`; no unchecked caller floating-point thresholds.

For the measured 64-bit layout, flat retains Entry16 × capacity; group retains
MutGroup32 × descriptor capacity plus Local4 × summed per-group capacity.
The exact minimal requested target is 16n or 32g+4n bytes respectively. These
are host layout sizes; code calculates actual typed capacities. Conversion
counts both live old storage and new staging plus caller-declared held scratch
or output wire capacity before any allocation. It checks actual capacities
again after allocation; if insufficient, staging is dropped and the old owner
returned. New entries are copied in exact canonical sorted order with the
same seed/generator/registry/world identity, revision, keys, base/value and
wire bytes; conversion never regenerates blocks or serializes a second wire.
No intermediate heap-sized conversion copy is required. No implicit dirty
acknowledgment, eviction or publication, and no reversible edit semantics
change: like the originals reverting to base removes the delta record.

The caller-declared `caller_reserved` is not an independently verified account
of arbitrary external objects. The logical limit covers old retained capacity,
new retained staging capacity and that declaration. It excludes stack, inline
metadata, registry/generator state, other caller objects, allocator rounding,
allocator-internal realloc overlap, fragmentation and physical RSS/OOM behavior.
Rust fallible reserve and pre-checks preserve authority on budget/refusal, but
this is not a guarantee against process termination by the OS/allocator. The
switch itself publishes only an entirely built checked target. The prior
representation remains valid on refused staging. Holding the output wire can
make a switch fail even when the target itself fits. A gate may still scan flat
entries to determine section count. Same-representation high-water capacity is
not compacted; empty release retains its previous explicit contract. The
5–7 density band prevents a density-only immediate reverse, but workloads
that repeatedly cross both thresholds can still repeatedly switch (measured).

## Correctness and methodology

`prepare.py` validates SHA-256 of all pinned approved inputs, rewrites only
path attributes in a fresh output directory and appends the two experiments.
`extension.rs` is the adaptive implementation; `tests.rs` adds four tests to
14 pinned flat/prepared/grouped tests (18 total). Tests cover exact canonical
wire/identity/revision across both directions, cap-1 with held output and
exact inclusive cap, non-gain and invalid policy, a prepared abort, boundary
hysteresis, no-op/refusal and six deterministic 128-section growth/revert
cycles. Independent review used separate BTreeMap and CRC wire oracle:
55,980 edits, 720 exact canonical wires, 58 switches and 662 stays/refusals;
separate custom/invalid policies and both-direction cap −1/exact/+1 PASS.
Independent raw review additionally recomputed all 120 CPU/wall phase statistics
from 360 rows, 15 allocator records and 47 boundary recurrences with exact
paired work/digest/cap/representation checks; approved source-only study.

Five synthetic lifecycle cases over 128 signed sections use identical authored
edit/read streams, prepared commits, independent BTreeMap model, exact pinned
flat SWD1 wire at every boundary and exact all 524,288 final materialized
cells. Source/expected generation, final validation, post-conversion trace
verification and allocation instrumentation are outside timed runs. Every
switch preserves the encoded wire exactly (`boundaries.csv` includes
individual decisions and the trace re-encodes after selection). `host5.csv`
and `host8.csv` contain 360 timing rows, 120 three-way groups. Each CPU/case
has 12 balanced groups, each of six order permutations twice; each path is
first/middle/last four times. Host `CLOCK_THREAD_CPUTIME_ID` (CPU ns) and
`Instant` wall times split edit/read replay, encode and explicit selection.
The total below sums those phases; no disk, game or GPU work. The selector's
time includes gate scans and conversion. Baselines have no selector work.
All paths run exact validation and full request traces, and share the same
4 MiB logical deltas cap and 16,384 entries limit. All source/synthetic
oracle/digest and timing work counts match. `alloc_probe` separately tracks
requested heap live/peak, including prepared edits/growth and held wire,
asserting selected conversion local peak = old+held+new; zero bytes after drop.

Linux x86_64 Intel Xeon Platinum 8573C virtual environment, Rust 1.97.0,
LLVM 22.1.6, `-O -C overflow-checks=yes`, pinned logical CPUs 5 & 8. This is
not two independent devices or identical-frequency isolation; noise/tails are
retained. `summary.json` gives paired median percent changes (negative better),
worst paired changes, absolute medians, nearest-rank P95 (max of 12), CPU/wall,
phase breakdown and wins/ties, not ratios of aggregate medians.

## Results: total thread CPU, including explicit boundary selection

Paired adaptive versus always-flat and always-grouped, CPU5 / CPU8. Wins are
adaptive lower time in paired groups (12 each).

| Lifecycle | Switches | vs flat | A faster than flat | vs grouped | A faster than grouped |
|---|---:|---:|---:|---:|---:|
| sparse→8→dense128→revert4→sparse | 2 | −92.57% / −93.16% | 12 / 12 | +9.44% / +2.51% | 5 / 5 |
| hysteresis band + unchanged stages | 2 | −27.79% / −6.13% | 9 / 6 | +26.68% / +40.15% | 3 / 3 |
| sparse only | 0 | −5.55% / +3.63% | 8 / 6 | −29.98% / −16.33% | 11 / 11 |
| dense burst before first selection | 1 | −71.85% / −71.11% | 12 / 12 | +256.37% / +271.55% | 0 / 0 |
| short repeated wide cycles | 8 | +4.12% / −20.27% | 6 / 7 | +33.19% / +58.11% | 2 / 3 |

Dense lifecycle absolute adaptive median CPU 10.43/11.26 ms versus flat
139.56/160.33 ms and grouped 10.22/11.11 ms. Adaptive selector totals
25.05/25.20 µs across 7 exact boundaries, including two conversions. Dense
first selector 62.55/79.30 µs across 3 boundaries, but initial flat mutation
cost remains. Short repeated wide cycles selector 36.38/38.85 µs across 9
boundaries, 8 large-threshold-crossing conversions (520 separate requested
allocations, zero reallocs). Thin/short workloads have noisy adverse tails:
short wide vs flat worst paired +196.05/+138.11%; hysteresis vs flat
+282.46/+46.66%; sparse vs flat +208.18/+182.38%. Do not treat the median
improvement in one band as universally faster.

Requested heap bytes, **final retained / full measured peak** (includes
prepared mutation staging, output wire and selection; not process RSS):

| Lifecycle | Flat | Grouped | Adaptive |
|---|---:|---:|---:|
| sparse→dense→revert | 262144 / 458860 | 4608 / 266348 | 8192 / 266348 |
| hysteresis band | 16384 / 28780 | 8192 / 20588 | 16384 / 36972 |
| sparse only | 2048 / 3692 | 4608 / 6404 | 2048 / 3692 |
| dense first burst | 262144 / 458860 | 69632 / 266348 | 69632 / 528492 |
| short wide cycles | 16384 / 28780 | 8192 / 20588 | 2048 / 36972 |

The dense lifecycle's largest boundary conversion is group→flat
69632+6252+8192=84076 B, below its 266348 B encode peak. This path reduces
peak versus flat 41.95% and final retained 96.88%, but final grouped is still
smaller. Sparse stays flat (no conversion), whereas always-grouped has 125%
more final backing. The dense-first conversion explicitly costs
262144+196716+69632=528492 B, **15.17% larger peak than always-flat**, nearly
twice always-grouped's full peak. Its target saves memory only after the
conversion. The threshold4 band case with equal 8192 B target/old yields
`NoGain`, stays grouped; entering at8 and exiting at1 switch once each.
The short wide trace has transient 36972 B versus baseline peaks 28780/20588;
switching repeatedly is not free. These negative results rule out default
or per-edit auto selection and any claim of optimal self-tuning. Consider
only explicit measured cold boundaries where workload history justifies
future grouped mutations and tolerated transient memory/cost; keep fixed
flat or grouped when history is known. No production recommendation without
actual target workload and device results.

## Reproduce (from this directory)

Set `RUSTC` to a Rust compiler with Android aarch64 std installed. The generator
requires a new directory and exact pinned source bytes.

```sh
D=$(mktemp -d)
OUT="$D/generated"
python3 prepare.py "$OUT"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --test "$OUT/delta.rs" -o "$D/test"
"$D/test"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes "$OUT/probe.rs" -o "$D/probe"
taskset -c 5 "$D/probe" > results/host5.csv
taskset -c 8 "$D/probe" > results/host8.csv
"$RUSTC" --edition=2024 -O -C overflow-checks=yes "$OUT/alloc_probe.rs" -o "$D/alloc"
taskset -c 7 "$D/alloc" > results/alloc.csv
"$D/probe" --trace 2> "$D/trace"
printf 'case,index,label,before,after,entries,sections,old_backing,new_backing,caller_reserved,peak_boundary,reason,target_estimate,required_peak,revision\n' > results/boundaries.csv
grep '^TRACE,' "$D/trace" | sed 's/^TRACE,//' >> results/boundaries.csv
python3 summarize.py
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --emit=obj "$OUT/probe.rs" -o "$D/probe-arm64.o"
sha256sum -c results/source-inputs.sha256
```

Adjust CPU affinity to available logical CPUs when reproducing elsewhere;
results should not be presumed identical. Android object compilation verifies
source language/target buildability only, not physical ARM performance.
