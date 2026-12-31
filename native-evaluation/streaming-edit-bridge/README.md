# Actual original editable signed-world transaction bridge (source-only)

**No production 0.17 change, no APK, no disk-save claim.** The existing
read-only 0.17 remains unchanged. This experiment connects the actual
shared original Game controller, validated signed SectionWorld/Owner, and
root flat SWD1 sparse generated-world delta. No second gameplay algorithm,
Minecraft import/assets/Java execution, survival inventory or automatic
save/unload. The separate guarded SWD1 durable store is not linked here;
a future trusted caller must prove actual store publication/readback.

## Exact source lineage and generation

generate.py pins SHA-256 of the frozen signed SectionWorld, signed Game
controller, and original 0.17 native generator. It mechanically adapts
only the SectionWorld/Session integration; the existing controller's
exact terminal ray/placement action block is extracted into one
apply_action method. Existing step_shared still calls that same block
after its unchanged movement/look processing. Deliberate bridge edit_ray
calls the exact ray-only helper **without** normalizing stored angles,
moving or changing look. This matters for tiny negative yaw normalized
to exactly TAU: another ordinary dt0 step would round it to0 and could
change a boundary ray. Old-vs-extracted legacy replay verifies unchanged
existing behavior. baseline_section.rs is benchmark-only exact original
dense SectionWorld with that forwarding helper, not another shipped
engine/algorithm.

Fixed original registry (same canonical eight original names as 0.17);
exact extracted mix/generated_id function-span SHA-256:
6028cf0dac78f524e65c0051518cadef9319a247c73c57438efe6fba748e566a.
SWD1 identity binds seed, that generator fingerprint, exact registry and
nonzero separate world instance ID (not person/account ID). No numeric
Minecraft state mapping. Single Y layer0, signed radius≤3, exact checked
Frame. Generate each entering section by Delta.materialize (base + sorted
exact changed cells), map approved original IDs to registry raw u16,
encode canonical MCC1 and load through existing checked Owner path. The
bridge never accepts arbitrary divergent caller-provided hot payloads.
No duplicate retained dense world; bounded per-section temporary u8/u16
generation/codec arrays and at most49 entering encoded snapshots. Dirty
or pin refusal retains old committed owner/frame/pose.

## Actual action transaction

- movement(dt,strafe,forward,look,jump) uses original controller action0/4
  only, no edit. Explicit edit_ray(expected_delta_revision,action) only
  accepts remove1/place2; checks expected revision before ray. No move,
  look, jump or angle normalization in edit command.
- Game finds the actual target and calls SectionWorld set only after
  original ray/collision/placement semantics. Validate exact signed
  key, local cell, actual stamped owner raw ID -> approved original
  ID, before-state air/solid rule, exact selected original line/new ID.
  Private bridge also rechecks current owner raw ID. Prepare root
  Delta::prepare_edit(expected_revision,key,before,new,exact generator):
  validates base/current/revision/cap and reserves growth without
  modifying delta. Call actual Owner.edit_line with exact stamp/canonical
  line. If owner refuses, dropping plan aborts including staged allocation.
  If actual owner changes, immediately commit prepared delta
  (infallible, no allocation) before publishing edit receipt containing
  key, before/after original IDs, delta revision and exact owner stamp.
  No ray hit or refusal changes neither owner/delta nor action-only pose.
  No process-panic/OOM/power-failure transaction guarantee.
- Conservative limits must be saveable: for max configured entry count
  N, require peak backing ≥max(2×N×sizeof(Entry),
  N×sizeof(Entry)+108+12×N), and N≤16384. Covers requested worst-case
  staged growth and canonical encode/decode (actual capacity/allocation
  checks still apply; OOM not guaranteed). No-ops do not create new
  revision; reverting to base removes stored entry, but changed revision
  remains dirty until authoritative save.

## Save boundary and memory

prepare_save(expected_revision) checks every resident hot cell against
exact materialized generator+delta, then creates sealed canonical SWD1
SavePlan bound to identity, revision and process Owner window ID. Plan
from another session or stale plan, wrong/corrupt readback or mismatched
cells fails before acknowledgement. Acknowledgement verifies exact current
plan/readback, resident materialized cells and exact owner stamped
canonical snapshots. SWD1 is the authoritative sparse saved representation,
not MCC1 files on disk: deterministic owner MCC1 comparison is a section
equivalence proof after trusted whole-world readback. No per-section public
ack bypass. Global saved_revision advances **only after all** owner dirty
flags acknowledged. Even a later internal owner-ack error leaving some
clean flags cannot permit a window shift/close: delta revision != saved
revision still blocks. Test simulates premature internal flag clear and
proves global gate. No implicit recovery or silent discard.

The private acknowledgement method itself verifies bytes, not physical
store provenance. Only test builds or explicit host --cfg synthetic_receipts
expose acknowledge_synthetic_readback, **memory-only test receipt**, never
a real disk save. A future durable adapter must own authoritative prior
bytes, use checked store create/CAS update and exact Ready primary load
readback, then invoke the private gate; Indeterminate/conflict must block
until explicit trusted reconciliation. Current open_checked_readback is
source-only and expects caller-supplied authoritative source bytes; tests
use exact synthetic readback, not disk persistence.

SaveAckMemory exposes conservative logical bounds with live owner payload,
owner metadata and delta backing; actual SavePlan Vec capacity, readback
logical length and **both** first owner snapshot + internal second
snapshot during exact acknowledgement. Each snapshot bound8,252B, max
canonical SWD1 wire196,716B, combined external logical upper409,936B
(2×SWD1 +2×snapshot), separate from Owner's own reservation cap. Caller
capacity beyond readback slice, multiple caller-kept plans, codec stack,
allocator metadata, framework/store I/O buffers and process PSS are not
claimed included. Caller should retain at most one outstanding plan.
Radius1 owner resident73,728B. Delta repeated place/revert retains128B
backing and no entries; no edit movement extra delta allocation. Editable
renderer must not use the deliberately smaller cap
from read-only terrain assumption; actual test uses 147,456 vertices hard
cap and bounded cache fallback.

## Verification

```sh
export RUSTC=/path/to/rustc
./run.sh /tmp/stream-edit
CPU=6 ./run-bench.sh /tmp/stream-edit-bench6 >/tmp/bench6.csv
CPU=7 ./run-bench.sh /tmp/stream-edit-bench7 >/tmp/bench7.csv
python3 summarize.py
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg synthetic_receipts independent.rs -o /tmp/stream-edit-review
/tmp/stream-edit-review
export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
./run-arm.sh /tmp/stream-edit-arm
```
Verified Rust1.97, x86_64 Mesa llvmpipe ES3 pbuffer160×120, actual
AArch64 API29 cross-link (real EGL/GLES symbols, one probe export and
four 16KiB PT_LOAD alignments); no physical ARM execution.

- 50 Rust tests pass, including inherited controller/owner/SWD1/codec
  tests, actual ray across negative X seam (place amber7, remove to base,
  remove generated target5), exact receipts, stale and cap1/cap0 refusal,
  wrong-owner and same-session stale stamp **actual Owner failure after
  prepared plan**, byte/stamp/backing retained, dirty blocks even empty
  delta, synthetic wrong/stale/foreign receipt refusal, exact synthetic
  ack, signed rebase/far teleport/return/reopen, every hot cell compared.
  Tiny negative yaw TAU: no-hit, refused and successful action preserve
  exact pose bits. Frozen old vs extracted100k actual legacy steps:
  exact pose/revision, VXL bytes/view matrix every64 and end.
- Actual existing streaming GLES3 renderer vs independent flat geometry14
  frames/268,800 exact RGBA8 and sampled quantized D24 pixels. Place/revert/
  remove/dirty refusal/synthetic clean/shift/far return/reopen, stable
  cache and cap refusal all exact. Candidate uses current owner stamps,
  no stale mesh on refused edits.
- Independent reviewed source re-run:742 edits,2,424 ray misses,334
  rejected,120 synthetic exact readback acknowledgements,120 signed/far
  shifts and reopened owners;9,216,000 cells, independent generator,
  BTreeMap sparse edits, CRC and exact SWD1 wire; action-only pose invariance.
- Benchmark preflight each affinity:100k actual controller steps incl20k
  actual ray edit pulses, exact pose every pulse, every cell/revision
  every64. No hidden movement/pose rollback claim.
- No actual user-world writes/physical saved state, phone FPS, memory PSS,
  battery/thermal, Minecraft/modpack compatibility claim.

## Paired CPU overhead

A historical original dense controller step or, for a fair isolated
transaction comparison, the same extracted direct ray-only gate **without
delta**. B actual bridge with SWD1 preflight/commit/receipt. Same original
generated owner cells, current pose/selected material and exact outputs.
Prewarm independent equivalent worlds outside timer, verify digests
including every resident raw cell, section revision/dirty, pose and edit
count. 16 alternating AB/BA pairs ×3 cases ×2 affinities=96 pairs, caller
thread CPU and wall separately. 50k movement steps or20k alternating real
place/remove pulses per batch; no actual disk/encoding within hot timer.
Setup/replay/digests separate. Shared host variance; no FPS claim.

| Case | CPU6 median A→B µs/step | CPU6 paired CPU change | CPU7 median A→B µs/step | CPU7 paired CPU change |
|---|---:|---:|---:|---:|
| Movement/look/jump | 0.3781→0.3910 | +2.4% | 0.4426→0.4340 | -1.4% |
| Historical dt0 step edits | 0.3508→0.3703 | +2.7% | 0.3634→0.4341 | +17.4% |
| Same ray-only direct vs SWD1 | 0.3492→0.4105 | +9.0% | 0.3744→0.4028 | +8.1% |

Correctness transaction overhead is measurable (~0.03–0.06µs difference
of medians per deliberate ray-only edit), not free; movement mixed small
differences, no robust gain/regression claim. Batch p90 of per-batch means
in raw summary, not frame P99. No production enablement before separate
actual durable store transaction and Android lifecycle gate.
