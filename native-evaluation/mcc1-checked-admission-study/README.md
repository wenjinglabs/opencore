# MCC1 checked borrowed admission / exact packed scan (isolated)

The prior authored-terrain D study found most actual section activation CPU
in canonical MCC1 encodes and checked decode/admission, not generation; see
`../original-scene-terrain-hybrid-study/results/profile-summary.csv`. This
separate source-pinned study keeps the *actual frozen original terrain A*
unchanged across all variants and does not modify production, SWD2, user worlds,
registry, wire format, owner budget, CRC, mesh, behavior or quality.

## Paths and invariants

A is the exact approved codec and actual 3D owner. The initial owner
and each staged job hold one canonical wire; `owned_decode` calls public
`ColdSection::parse`, which validates full size/header/registry/origin/CRC,
every raw ID, ordered exact canonical palette, every local index and all used
slots, then allocates a second owned wire copy and recomputes dominant; it
decodes to one hot u16 box. The retained duplicate copy is transient.

B factors the *same* parser and decode into crate-internal immutable
`CheckedSection<'a>`, private fields, no raw caller constructor. The
owner borrows the exact input while all validations execute and hot decode
completes; ordinary safe Rust lifetime prevents mutation while checked.
External `fill_bytes` still copies bounded untrusted input and actual
`stage` validates it identically, not just canonical internal jobs.
Public owning `ColdSection::parse` still returns exactly its prior owned
copy; encode, registry identity, all error order, checksum, bounded origin,
decode paths, hot allocation checks and authority are unchanged.
No trusted-flag bypass, prevalidated unchecked pointer, raw borrow escape,
checksum skip, or memory limit reduction. Conservative owner/worker
ledger still reserves the codec-copy worst case, even after physical
duplicate elimination. This intentionally preserves admission/refusal,
peak *logical* reservation and all stamp/payload semantics.

C is B plus:
* For packed width1/2/4/8 only, count exact 256 byte frequencies in one
  bounded u16 histogram (each count≤4096). For every present byte value,
  expand **all** its lane indices into exact used-index bitset and reject
  any ill-formed lane. This is equivalent to checking every cell because
  lane interpretation is a deterministic function of the exact byte.
  Palette sorting and valid-ID check run first, and any Index error still
  precedes unused-palette NonCanonical. Width0/16 retain old rules.
  Use the same histogram for repeated byte candidates, exact 7/8 full
  word threshold check remains. No sampling, probabilistic mask, altered
  CRC or ignored unknowns. The original already used a 512B histogram
  for dominant; C adds no heap or retained table.
* Encode the same sorted palette and exact wire bytes with fixed 1/2/4/8
  lane packing instead of a variable-width inner loop. Raw domain checks
  and canonical selection (uniform/packed/dense), CRC and palette
  unchanged. No unsafe block in candidate codec.

`prepare.py` builds original scene's existing pinned source closure with
only these exact source-local transformations. Variant A links original
source; B/C use candidate file generated from exact source hash
7a23d91a… and immutable registry/CRC pins. Normal source includes no
test-only capture; `--wire-oracle` separately captures actual codec output
from two pinned BudgetedOwner call sites. No actual MC data/pack/assets.
 
## Gates

Each B/C vs untouched baseline independent codec module:
336 exact canonical sections incl all width boundaries, wide 4096-declared
registry, random/sparse/palette edge distributions (1,376,256 raw cells,
all three decode paths each; borrowed and public owned parity),
12,320 repaired/unrepaired wire mutations (not all invalid: valid results
also compared exactly), full 65,536 raw-code domain, false/foreign registry
and unchanged destination on mismatch. Full old/new Result error variants
match, not only success count. 34 existing actual owner/budget/controller/
world/adapter tests each B/C pass, including raw ingress, stale/foreign
jobs, memory quotas, cancel and exact publication checks.

Separate untouched original-world A/B/C executable writes full synthetic,
byte-by-byte actual state/wire records including all committed raw cells,
authority/stamps (only actual process-owner identity normalized), exact
pose/global bits, counters, budget and explicit errors. Byte cmp A=B=C
passed 223 actual canonical wire captures, nine committed scene checkpoints,
97 staged sections, signed extreme shifts/teleports, constrained/refused
operations, cancellation and production UI default spawn. Compare actual
state binaries (not only digest) in scratch; public results retain only
hash and counts. SHA256 f7f28d0099235bfeb2d57135f9701af1aa0f0cdeeea02164d74de00171a1e6f5.

## Measured host timing

Standalone persistent A/B/C processes, each pinned to the same single host
logical CPU during a run, alternated by parent driver (actual AB/BA order,
8 each). Same per-operation thread CPU ns plus elapsed monotonic wall;
startup/IPC, setup/drop (except raw intentional codec allocation/drop),
digest calculation outside measured work. Raw encodes and checked
reopen+decode: 256 sections/sample; actual complete original open and
begin/every stage/commit-or-cancel: eight operations/sample. Reopen A
uses original parse+decode, B/C borrowed checked parse+same decode; public
owning parse is not being falsely reported as allocation-free. Output
full-state rolling raw digest and exact count across each measured pair.
Independent byte oracle above is the stronger correctness proof.
1,984 complete paired rows = 31 workloads × two comparisons ×16 pairs ×
two affinities. `summary.csv` reports normalized absolute ns/section or
ns/operation, CPU and wall, medians, per-pair delta/number of wins,
nearest-rank P95 (n16=max). Host was shared and outliers retained, not a
physical phone benchmark or cross-study direct comparison of absolute times.

* B alone has mixed CPU medians/tails despite real allocation reduction;
  e.g. odd cancel CPU7 +24.8%. No claim of CPU speed for B.
* C packed checked reopen all seven packed cases: median CPU lower
  37..87% (CPU5) and 38..95% (CPU7). Uniform and dense paths near-flat
  or mixed, not generalized speed. C fixed-width encode often improves
  packed medians but sparse width1 encode tail +302.5%/+226.5%. Uniform
  reopen CPU5 P95 +1656% on sub-microsecond typical work (A median176ns,
  C169ns; isolated max A197ns C3454ns). Full raw values retained.
* Actual complete C vs A: 25/26 CPU medians lower. Example CPU ms/operation:

|work|CPU5 A→C|CPU7 A→C|
|---|---:|---:|
|near open|3.053→2.225 (-27.1%)|5.552→3.694 (-33.5%)|
|near shift commit|3.118→2.508 (-19.6%)|3.586→3.078 (-14.2%)|
|far shift cancel|1.410→0.886 (-37.2%)|1.226→0.961 (-21.6%)|
|far teleport commit|2.482→2.631 (+6.0%)|3.587→2.902 (-19.1%)|
|odd shift cancel|3.426→2.377 (-30.6%)|1.871→1.522 (-18.6%)|
|exact production UI open|3.594→2.779 (-22.7%)|1.567→1.244 (-20.6%)|

UI-open CPU tails −28.7%/+4.3%; near shift CPU7 +66.0%, odd cancel CPU7
+94.3%, far teleport CPU5 +15.1%. We do not dismiss these as proven
scheduler noise or infer a mobile win. CPU/wall and absolute values for all
cases and both variants in CSV. No claim about physical FPS/power/startup.

## Separate requested-backings allocation gate

Instrumented global allocator delegates unchanged to System, tracks
requested allocation/reallocation sizes and live/peak backing in a single
thread while explicit complete operation runs (not physical allocator
overhead/RSS/stack). No timing comparisons from the instrumented build.
One exact operation in each variant/workload; exact digest and work.
A/B/C raw encode p8 each one 2124B allocation; checked reopen A one
2124B alloc and B/C zero. Actual examples:

|work|A allocs → B/C|cumulative requested B|peak requested B|
|---|---:|---:|---:|
|default UI open|75→57|204722→177374|149548→149548|
|near shift complete|46→32|155108→135212|268920→266800|

Both B/C identical counts/backings. Actual final live requested 149376B
unchanged for both routes, initial and staged reservations unchanged.
Open peak is dominated elsewhere so transient copies removed do not
magically lower its peak. Reallocation cumulative counts new request
size (includes replacement), peak tracks live requested after realloc and
does not claim allocator transient old+new or RSS. Stage peak includes
tracked prior resident owner allocation, not registry/setup outside scope.

## ARM64 construction and decision

A/B/C cross-link actual API29 AArch64 diagnostic shared library (test-only
Rust ABI exports, not C/JNI API), all 4 PT_LOAD 0x4000 alignment. Exact
libraries in scratch; export/prologue/body and hash in arm results.
Encode function body A/B2152, C3084 bytes; parse A1396/B1352/C1076; actual
owned_decode624/592/592. Compiler's parse prologue frame688 B all three;
encode A/B5056 and C5072 B (not total stack/call-chain). Full unstripped
diagnostic DSO sizes depend on DWARF/debug paths and are not release APK
size. No executed physical ARM performance evidence.

**Reject global production adoption/default and automatic adaptive choice
from this host evidence.** B is bounded backing/copy reduction with mixed
latency; C is a strong optional follow-up for actual physical ARM and
renderer/end-to-end tails. No new assumption about hardware or integrity,
no change to frozen production, SWD2, storage or registry.

Reproduce in fresh scratch using `RUSTC`, `NDK_BIN`, `CPU1=5 CPU2=7`,
`VERIFY_CPU=2 ./run.sh /new/scratch/mcc1`. Exact source/result hashes are
in `results/SHA256SUMS` (wall/CPU timings need not repeat exactly).
