# Read-only hot resident section lookup

An additive API on the original bounded typed owner. Existing
`Owner::view`, `get` (registry StateId), stamped edits, dirty/pin state,
move/commit/save and failure semantics remain unchanged. No game or APK
integration, no ownership representation change and no unsafe code in the
new read methods.

## API and invariants

- `view_cells(Key) -> Option<&[u16;4096]>` returns a borrowed table of
  current registry-validated raw IDs. For collision/ray queries that
  already know their section key and local index, this avoids copying
  an unnecessary complete stamp/origin/registry fingerprint and avoids the
  second modular slot lookup. A borrower cannot mutate or evict the Owner
  while the table is borrowed; no retained raw pointer.
- `cell(Key,index) -> Result<Option<u16>,Error>` checks index first
  (invalid >=4096 is Coordinate regardless of resident state), then the
  same current table. Raw numeric IDs are tied to the immutable owner's
  registry; a present raw ID **0 is Some(0)**, not missing. This API does
  not classify actual gameplay shapes, air, collision or mod behavior.
  A caller must maintain the correct registry/material policy. Use stamped
  `view` for edits, signatures or any identity/provenance validation.
- `block_cell(x,y,z) -> Option<u16>` takes absolute signed block
  coordinates, not the controller's relative frame. Euclidean division
  maps negatives and section seams; wrong Y layer, unloaded/out-of-domain
  or extreme i32 coordinates return unavailable None, not fabricated air.
  Section origin bounds are as in Owner (signed aligned ±30M; a loaded
  section includes its local cells 0..15), not a vanilla world-border
  policy. A caller that distinguishes Outside/Unsupported/Missing must
  still apply that classification.

The single exact Hot ring lookup works because the private planner and
payload owner are one synchronous atomic ownership transaction: both empty
at construction; begin/stage/cancel only mutate separate pending state;
all fallible commit validations occur before planner mutation; once the
planner succeeds, the previous and incoming hot slots are dropped/moved
infallibly through already checked private indices before returning.
All edits validate current stamp and canonical line before dirty mark and
the corresponding payload cell update; pin/save do not change payload.
No public operation observes partially committed metadata or pending
bytes. A query compares its entire signed Key to the stored Hot key,
not only its ring residue, so aliases never read the wrong section. There
is no extra cache, mutable view, inferred missing-as-air or stale write
authorization. The owner remains authoritative; a future representation
change must preserve this equality/atomicity invariant or update the
fast read path and tests.

## Reproduce

```sh
rustc --edition=2024 -O --test owner.rs -o /tmp/owner-read-tests
/tmp/owner-read-tests --test-threads=1
rustc --edition=2024 -O lookup_probe.rs -o /tmp/owner-lookup-probe
taskset -c 6 /tmp/owner-lookup-probe > lookup-results/host-paired.csv
python3 summarize_lookup.py
rustc --edition=2024 -O --target aarch64-linux-android --emit=obj lookup_probe.rs -o /tmp/owner-lookup-arm.o
```

18 Rust tests pass. New tests compare full raw arrays, each of 4096
local cells, independent signed absolute coordinate reconstruction and
existing typed get across actual staged/failed/committed/canceled
requests, high registry IDs, known air vs missing, dirty/readback,
pin/reload/stale stamps, different radius/planner paths, signed seams,
extreme loaded origin layers and all i32 endpoint probes. Two larger
tests alone perform 5,935,104 exact loaded-cell comparisons
(1,327,104 signed layer/extreme moves + 4,608,000 mixed moves).
ARM64 Android object compile-only, not linked/executed.

Five deterministic synthetic query workloads share the same validated
typed owner. 65536 precomputed query samples, 32 repetitions per timed
path = 2,097,152 reads. Local collision-like neighborhood, linear short
rays across signed section seams, 80/20 mixed resident/missing at r7,
random resident at r16 near signed section bounds, and all-unloaded ring
aliases/extreme i32. Each sample independently computes its Euclidean
location and expected raw value from original synthetic inputs, compares
all five APIs, then timing uses matched digest/miss counts. No actual
game simulation/GPU, I/O, mod or phone data. Each path receives one equal
warm-up trace. Twenty balanced path orders per workload (four at each
position); per-run thread CPU and monotonic wall, identical queries,
logical backing/capacity and no additional state for the fast paths.
Timed trace includes input-read, hash and missing bookkeeping; absolute
ns/query differences are host measurements of this complete loop, not
a bare machine instruction cost nor device FPS.

Original owner source archived in its prior result hashes predates this
additive API and tests. New exact inputs and evidence are in
[lookup-results](lookup-results). No compiled objects, game data,
private user data or APK included.

## Host results

500 timed runs, 100 balanced five-way groups, all matched exact query and
missing counts and digests. Median complete-loop thread CPU ns/read
(individual path medians) and paired median CPU delta:

| Trace | Stamped section view | Borrowed cells | Checked cell | Checked cell vs stamped | Global view | Global block | Global block vs view |
|---|---:|---:|---:|---:|---:|---:|---:|
| Local collision-like r2 | 13.255 | 7.159 | 7.399 | −43.68% | 14.264 | 8.019 | −44.64% |
| Signed seam rays r2 | 13.299 | 8.079 | 7.704 | −44.31% | 14.777 | 8.528 | −41.82% |
| Mixed random r7 | 25.963 | 16.813 | 16.779 | −34.71% | 26.680 | 18.174 | −31.95% |
| Large resident random r16 | 40.597 | 23.498 | 22.913 | −43.07% | 40.523 | 25.774 | −34.74% |
| Missing/alias r2 | 8.215 | 7.597 | 8.235 | −0.77% | 9.022 | 7.827 | −12.81% |

Checked cell wins all 20/20 pairs in the first four cases; absolute paired
median reductions 5.82/5.72/9.15/16.80 ns. Its p95 of paired total-thread-CPU
ratios is −33.10/−30.71/−27.83/−32.26%, respectively. All-missing is
different: baseline already returns after metadata lookup; checked cell
11/20 wins and p95 **+47.37%**, worst +179.33%, no robust speedup.
Absolute block path gains in resident/mixed cases, but one seam-ray pair
regressed +14.11% and the all-missing paired p95 is +19.01%.
No universal fastest-path claim, no on-device latency/FPS inference.

All paths have the same owner inline size (328 B), existing resident
payload backing (204800/1843200/8921088 B for r2/r7/r16) and reported
metadata backing (1480/12680/61064 B), unchanged source layout.
These are separate logical accounting views; do not sum inline and
metadata to claim process RSS. The new immutable read methods require
zero persistent allocation, no new owner field, and no per-read heap
allocation. Use only when a consumer needs current raw cell data, not
its full stamp/identity: a collision/ray or other read-only controller
may select the checked/borrowed method with the same external material
classification. Cache validation and any write still use exact stamped
view. There is no automatic production controller or APK switch here.
