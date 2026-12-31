# Authored 3D terrain fill: exact hybrid D / attribution (isolated)

This is a source-only follow-up to `original-scene-terrain-fill-study`.
No production source, SWD2/editable generation, save format, registry, input,
renderer, owner/budget, asset, or quality change. Original A is the exact
read-only authored terrain's per-cell generator; B is the preceding checked
column descriptor candidate; D is the new sparse/contiguous hybrid. It does
not generate official Minecraft terrain. The parent study's pinned generator
builds actual OriginalSession, owner and MCC1 codec sources. Here
`prepare.py` requires the exact prior generator and B fragment SHA-256.
The generated D replaces only the pure terrain fill, with method visibility
for this stand-alone benchmark. The test-only `--wire-oracle` and separately
instrumented `--profile` trees never change the normal benchmark build.

## D algorithm and exactness

Valid sections use global signed X/Y/Z, local x,z in 0..15 and local global
bands modulo 32 via Euclidean signed section parity. Preserve the original
wrapping u32 x/z hash, seed, registry IDs and x-fastest memory order.
The ordinary column heights are exactly 12..14; corridor heights 13..16.
Below local band y10 all cells are rock; above y18 all are air.
For the high (y parity odd) section initialize all 4096 cells to the registry's
air ID, then patch exactly corridor top16, three declared amber pillar
coordinates and one declared brown wood coordinate in the appropriate signed
z half. The amber count above y15 is h-11; brown count is h-12. No unneeded
hash per column. For even y fill bottom10 rock and remaining planes air,
write ordinary column's variable top/fill/rock and the decorations. The
five corridor rows share each of four x groups' heights; generate one 16-u16
row for each of six variable planes and copy the identical row to all five.
No alternate gameplay behavior or unknown material coercion. This is
strictly tied to this specific original terrain grammar, not a generic
optimizer for arbitrary generators. It takes only already-valid section keys.

D has named row scratch 32 B, no extra heap beyond caller's unchanged
4096-u16 output (8192 B). That is not process RSS or total stack. Actual ARM64
API29 library links with all four PT_LOAD 16 KiB alignment. Disassembly shows
Terrain::cells body sizes A332, B712, D1944 bytes, prologue frame allocation
A16, B96, D96 bytes on this exact compiler (not total nested call stack).
More cold code in D is a tradeoff, not automatically a win. No physical ARM
execution or timing.

## Oracle

* 49,152 descriptor truth-table comparisons of A; separate exact 49,152
  actual D local bx/bz/ly/hash-modulo combinations observed and verified.
* 33,030,144 exact raw u16 cells per A/B/D, covering signed extremes,
  multiple seeds, checked altered numeric registries, all seven generated
  material IDs and the actual scene boundaries. 434 exact canonical MCC1
  encodings.
* Test-only captures of actual authoritative wire strings: 223 A/B/D exact
  initial or staged section byte strings, not reconstructed approximations.
  Nine committed scene checkpoints and 97 actual staged sections per
  variant, exact raw cells, pose, frame, origins, stamps (process owner ID
  only normalized), payload tags, admission/counter/budget data. Cancellation,
  refused/limited operations and teleport included.
* A separate untimed production-registry UI-default open (seed41 and default
  spawn) compares all 18 actual canonical wire strings, 73,728 raw cells each,
  full pose/frame/stamps/counters/budget. Initial payload tags are zero by
  design, so the timed UI open's all-zero aggregate digest is weak and
  **not** an equality proof. Exact untimed wire and state oracle is the proof.

## Measurements and decision

Linux host x86_64, one pinned thread at a time, two affinities 5 and 7.
Rust opt3/codegen-units1. Timer: thread CPU ns + monotonic elapsed wall.
Each case has 16 balanced AB/BA (8 each) pairs at each affinity, alternating
execution. Raw work: 2048 completed sections/sample; actual work: eight
completed operations/sample. Actual open measures construction through
complete admitted owner state; complete shift commit, staged shift cancel
and teleport commit measure begin, every actual encode/decode/admission,
and actual final commit/cancel; setup and drop outside measured operations.
The exact same work and output checks precede every comparison. 960 paired
rows in host CSVs; separate production-default UI-open 64 pairs, total
1024 pairs. `summary.csv` and `ui-open-summary.csv` record absolute normalized
CPU/wall ns median and P95, per-pair deltas and wins. Nearest-rank P95 is
the maximum of n=16, deliberately exposing noisy tails rather than hiding
them. These are not mobile FPS, cold app startup, GPU or energy results.

A representative B→D thread CPU (us/raw-section, ms/actual-operation):
| case | CPU5 B→D | CPU7 B→D |
|---|---:|---:|
| raw even | 16.338→4.879 (-70.1%) |14.961→4.417 (-70.5%)|
| raw odd |9.940→0.603 (-93.9%)|4.136→0.188 (-95.5%)|
| raw signed mixed |14.351→2.451 (-82.9%)|6.817→1.101 (-83.9%)|
| near open |2.607→2.392 (-8.2%)|1.969→1.888 (-4.1%)|
| odd full shift commit |1.817→1.464 (-19.4%)|1.882→1.410 (-25.1%)|
| far open |2.339→2.155 (-7.8%)|2.186→2.523 (+15.4%)|
| odd staged shift cancel |1.522→1.617 (+6.3%)|1.952→2.284 (+17.0%)|
| actual UI-default open |1.615→1.806 (+11.8%)|1.692→1.827 (+8.0%)|

General actual work improves many medians but not every case. Near open
P95 +5.8/+5.1%; far open CPU5 P95 +349.3%; far teleport CPU7 +125.1%;
odd shift cancel CPU5 +123.0%; UI-default open tails +6.0/-5.2%. D vs
original A default UI median CPU -27.1/-18.3% but P95 +43.8/-12.5%.
Wall and all A/D, B/D route cases are in the full summaries. The raw kernel
win, although exact, does not reduce robust end-to-end long tails.

### Attribution, not benchmark speed

The separate instrumented tree inserts clocks around actual section fill,
ColdSection::encode/EncodedJob::encode, and owned_decode/Session::stage.
Do not compare these absolute times against the normal measurements;
clock calls+instrumentation perturb the work. Four actual operations/sample,
8 balanced B/D pairs per actual case/work and affinity, 192 pairs (384
side rows), 96 summary metrics. Side rows are printed B then D with actual
execution order explicitly BD or DB. All exact even/odd section counts and
encoded byte totals match, all intervals sum to total. Other is remaining
begin/commit/allocation/clock overhead. Per-workload median component shares,
then the median of those 12 values (component medians independently,
so not an additive partition of one sample):

| affinity / variant | fill CPU share | encode | decode/admit |
|---|---:|---:|---:|
|5 B|3.78%|42.29%|42.80%|
|5 D|1.06%|47.46%|43.86%|
|7 B|4.31%|42.70%|37.88%|
|7 D|1.07%|52.75%|41.49%|

B's per-workload median fill share ranges 2.59..18.12% (5), 2.74..11.70%
(7); D 0.85..1.37% (5), 0.61..1.60% (7). Thus actual encoding and checked
decode/admission dominate this attribution, not terrain generation itself.
It cannot attribute the exact outlier in a different uninstrumented sample
to any component. A future exact single-transaction codec/admission
experiment needs separate measurement and review, preserving all validation
and budgets (no skipped integrity check, no unsafe shortcut).

**Reject D default/adaptive switch.** B remains only an optional prior
candidate, pending physical ARM and whole-render workflow evidence; neither
a raw kernel win nor x86 host attribution justifies changing production.
No battery, frame-rate, process memory, or physical ARM performance claim.

## Reproduce

Run from this directory on the same pinned project tree:
```sh
CPU1=5 CPU2=7 VERIFY_CPU=1 RUSTC=/path/to/rustc NDK_BIN=/path/to/ndk/bin \
  ./run.sh /new/scratch/terrain-hybrid
```
The runner creates separate fresh verification, normal, and profile trees.
Host affinity labels are not hardware core classes. Results may vary from
the captured raw timing; the exact correctness results must agree.
`results/SHA256SUMS` inventories this study's frozen source/results.
