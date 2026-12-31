# Optional uniform-aware typed section **residency** owner

An integrated memory-pressure candidate, not a second game engine and not
a replacement/default for the existing dense Owner, mobile controller,
mesh renderer or APK. Actual existing registry, planner and validated
MCC1 codec are reused; original dense Owner source remains unchanged by
this component. Single Y-layer signed window. MCC1-only candidate:
existing dense MCS2 support is unaffected but not implemented here.
No raw Minecraft files, actual source cells, mod, network or disk work.

## Read/write and ownership contract

- `UniformOwner::new(registry,radius,layer,Limits)`: same validated
  registry and bounded signed planner. Present payload is
  uniform `u16` inline or dense `Box<[u16;4096]>`; a uniform is **a
  present raw state**, not necessarily air. Missing is distinct None.
  `view_cells(Key)` returns a read-only enum, and `view(Key)` returns
  exact current stamp/origin/registry fingerprint and enum. `cell` and
  `block_cell` use exact committed Hot key equality, checked local
  index or signed Euclidean absolute coordinates, no stale raw pointer,
  no mutable array or fabricated air. Use the stamped view for writes /
  cache signatures, and apply caller's own material/collision semantics.
- Explicit two-phase staging: `incoming_count(target)` gives exact
  number of new sections. `begin_move(target,max_incoming_dense)`
  requires a caller-supplied **upper bound** on nonuniform incoming count
  (not a declaration of actual validated contents). Passing the full
  incoming count is safe but more conservative; a source index can
  supply a tighter bound before prepare. Preflight all old resident
  backing + all declared incoming dense backing + one worst-case codec
  scratch, and old/all incoming object counts including uniform slots
  plus temporary representation. Both must fit explicit caps.
  Successful prepare supersedes/drops prior pending; failed prepare
  preserves existing pending. Exact ordered keys via `incoming`.
- For actual `stage`, stale request, wrong key, duplicate and exact
  origin/registry/CRC/canonical/known raw state validation govern
  acceptance. Canonical MCC1 width0 specialized borrowed validator
  reproduces the narrow existing checked parser's exact header,
  reserved bytes, size (62), registry fp, aligned origin, CRC and
  valid single palette code acceptance. No allocation or copy of
  4096 cells or source bytes on that stage (tested with counting
  allocator). Nonzero width uses **existing** exact ColdSection parser
  and adaptive decode to ordinary dense u16; the declared dense limit
  is checked before any allocation. If exhausted, a non-width0 attempt
  cancels the entire pending request (caller must replan); old resident,
  stamps, dirty/pin state unchanged. Corrupt uniform/codec/origin stages
  otherwise reject without publishing. No async loader assumed. No
  caller bytes retained by reference.
- Every incoming must be validated/owned before commit. Exact
  planner request/epoch and all old dirty/pin/key consistency checks
  precede mutation; metadata commit then infallible old/new Hot
  drops/moves. Misses/failed/superseded attempts never expose pending
  data. Actual dirty or pinned leaving sections refuse, no implicit
  eviction or clean state. Same generation/revision semantics as dense
  owner (distinct owner identities per instance). No cross-owner stamp
  reuse. Exact same neighbor/center stamp information is available to
  future derived consumers, but this component does not integrate the
  existing dense-only mesh pipeline/controller.
- Edit validates stamp, address, canonical registry line and value.
  No-op preserves stamp and pending, no promotion. First changed cell
  on inline uniform explicitly preflights an additional dense array
  (8192 B) and temporary object while **old and pending** payloads still
  coexist, allocates before fallible dirty+revision update, then replaces
  and cancels pending only on success. Insufficient count/byte budget
  is atomic refusal; no dirty change or hidden state loss. Dense edits
  never implicitly compact while hot even when every cell is identical.
  On an explicitly evicted, saved and later reloaded width0 section the
  usual cold activation chooses uniform again.
- Snapshot returns exact canonical MCC1 caller-owned encoded bytes.
  Uniform path constructs only fixed 62-byte stack wire and returns
  original ColdSection checked copy; differential tests prove same
  bytes as full-array codec encode. Dense uses existing encode. Reserve
  count+1 and relevant 62/8252 byte encoded backing before allocation.
  `acknowledge_saved` uses exact current stamp and deterministic encoded
  readback bytes, never a bare clean flag. This is readback comparison,
  not OS writes or durability proof. With extremely low caps, read-only
  uniform windows can function even at zero payload-byte cap, but
  promotion or snapshot may refuse; choose save headroom if intended
  to modify and unload dirty data.

Memory bounds: dense array heap backing + reserved parsed/encoded codec
heap backing and object counts. Uniform tags, keys, ring slots, planner
and pending vectors are charged in **separate bounded metadata**;
commit leave/ack vector scratch is separately measured. Count caps
include uniform records. Peak current retained, conservative actual
temporary reservations and successful full-plan reservation are reported
separately. Allocation before dirty promotion holds prior backing and
pending objects in its preflight. Excludes caller-owned incoming/save
bytes, fixed local stack arrays/codec stack scratch, registry, allocator
overhead and physical RSS/GPU. A budget is not an OOM-proof allocation
guarantee.

## Exact tests

```sh
rustc --edition=2024 -O --test owner.rs -o /tmp/uniform-owner-tests
/tmp/uniform-owner-tests --test-threads=1
rustc --edition=2024 -O probe.rs -o /tmp/uniform-owner-probe
taskset -c 6 /tmp/uniform-owner-probe > results/host-paired6.csv
taskset -c 5 /tmp/uniform-owner-probe > results/host-paired5.csv
python3 summarize.py
rustc --edition=2024 -O --target aarch64-linux-android --emit=obj probe.rs -o /tmp/uniform-owner-arm.o
```

25 Rust tests pass (18 inherited dense/planner/codec tests + 7 new).
Width0 compare with original parser/encode over valid states, signed
origins, lengths, >1500 deterministic mutations and repaired CRCs,
foreign fingerprint and unknown raw codes, counting allocator for
borrowed parser and width0 stage/read, explicit zero cap/false
declaration, incomplete/corrupt/duplicate/stale/pending/cancel cases,
byte and object promotion preflight, dirty/pin/readback/noop/eviction
constraints. Actual paired dense/uniform owner over 144 mixed moves
(two planner modes/radii), all 4096 values per resident/overlap section
and exact stamps excluding distinct owner instance id, raw absolute and
per-key reads, high typed states, negative and extreme layers; compare
canonical save bytes and final revisions/dirty/pin. ARM64 object
compile-only, no actual device link/run.

## Host workload

Uses shared [workload-shape/profile.rs](../workload-shape/profile.rs)
initial cardinality marginals (216 anonymous synthetic sections,
135 uniform/81 mixed) from actual aggregate QA, independently generated
shuffled local indices mapped to *original synthetic* registry extension
IDs 256..290, not game state names/positions or actual correlations.
The source map is a synthetic 18x12 rectangle; fixed windows are
subsets, not asserted to match any actual gameplay trace. Exact same
cold blobs, dense Owner and UniformOwner, one initialization prior to
timing, CPU6 and CPU5, 12 alternating AB/BA pairs each (240 final
pairs across 10 cases). External source is caller-owned, included on
both paths but excluded from owner backing accounting. Uniform
declaration counts are computed from source width metadata inside timed
movement (no temporary key vector); actual stage still validates.

Movement step/diagonal/teleport includes actual planned staged
checked MCC1 and commit + sampled read. Whole-section exact numeric
sum exploits uniform multiply (arithmetic proxy, **not** solidity).
Single-cell local neighborhood/ray-seam/random with deterministic
20% alias missing for random; separate local immutable borrow
per 64-cell group. First differing edit promotion burst and repeated
dense edit burst after identical logical setup; no dirty save in timing.
Matched operations/loads/misses and read digests. Exact final every
resident cell independently decoded from the original source plus
declared edits, generation/revision/dirty/pin digest; separate unit and
independent state tests verify all stage/update behavior. Timing includes
input lookup, digest and normal operation overhead. Peak retained and
reserved include initial loading in both; dense plan column repeats
its observed full-stage reservation (no separate old plan metric,
equal for completed fully dense loading here). All results CPU/wall on
x86_64 host, no GPU/physical memory/thermal/game/frame claims.

## Results and decision

Independent review also passed 380 actual window moves, 410,812,416
exact live values, 8,202 refusal paths, and exhaustive 65,536 candidate
width0 raw IDs (4,211 valid, 61,325 invalid) and 510 repaired malformed
records. No correctness or budget blocker. Final result CPU6/CPU5
paired median thread CPU changes (B uniform vs A dense):

| Work | CPU6 | CPU5 | Wins CPU6/5 (each 12) |
|---|---:|---:|---:|
| Step r2 | +1.74% | +6.74% | 5/5 |
| Diagonal r3 | −12.55% | −15.31% | 7/8 |
| Teleport r2 | −1.15% | −8.41% | 6/9 |
| Whole-section exact sum r5 | **−65.48%** | **−69.65%** | 12/12 |
| Local direct r5 | −3.46% | −5.23% | 8/7 |
| Ray-seam direct r5 | +15.33% | −0.51% | 2/6 |
| Mixed random direct r5 | **+34.36%** | **+35.38%** | 0/2 |
| First promotion burst r5 | **+215.11%** | **+189.28%** | 0/0 |
| Repeated dense edits r5 | −12.39% | +21.78% | 7/3 |
| Local borrowed r5 | −3.17% | +1.35% | 7/5 |

Final active r5 source subset contains 83 uniform and 38 nonuniform
sections: resident cell backing 991232→311296 B (**−68.60%**),
metadata 6856→7824 B (separate); selected resident backing+metadata
998088→319120 B (−68.03%). Peak guarded byte reservation
999484→319548 B. Once first edit promotes all 83 original uniform
sections, both policies have 991232 B resident cell backing and B has
higher metadata; no saving remains there. Median promotion complete
operation 197→624 ns on CPU6, 218→670 ns on CPU5, not bare allocation
time. Cap rejection is explicit, never evict dirty payloads. For
movement, final payload/peak reserved bytes:

| Trace | A resident → B resident | A peak reserved → B peak reserved |
|---|---:|---:|
| Step r2 | 204800 → 81920 | 254012 → 106556 |
| Diagonal r3 | 401408 → 114688 | 516156 → 139324 |
| Teleport r2 | 204800 → 65536 | 417852 → 122940 |

These byte reductions are robust logical ownership measurements, not
total process or GPU memory. Movement timing was noisy (all cases have
losing pairs, e.g. CPU6 diagonal worst +104.90%). Local borrow/direct,
ray and dense edit timing also not robust universal wins. Random lookup
and first promotion consistently regress: keep **dense Owner for
active arbitrary collision/raycast workloads by default**; optional
uniform policy only for explicit memory-pressure or bulk homogeneous
section users with budgets and promotion headroom, after future actual
device workload validation. Whole-section arithmetic fast path is
measured but does not prove rendering or gameplay optimization.
No production selector, no FPS/power/thermal extrapolation.

Initial temporary-view/scalar and allocating declaration trial is
retained in results/host-view-trial.csv with trial source hashes and
reverse patch; final scalar path is direct Hot match (same exact
validated key/index); final declaration avoids extra key Vec. Trial
and final measurements were not paired against one another and **do
not establish a speed improvement from this scalar simplification**.
All paired raw data and exact source hashes are in [results](results).
