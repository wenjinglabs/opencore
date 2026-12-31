# Original column-plan materialization (isolated; candidate only)

Selected original .25 finite 3D F256 source, never Minecraft/Java/modpack
execution. Separate comparison of original A against column C; not adopting
the rejected gap-only B from finite-materialize-direct. Pins all 331 exact
selected source leaves via the frozen 21-file baseline study manifest
(SHA256 5fe3e0f7aa13a9aaffdf39ac6edd1a9dcb8b62beade35fffe50c75cd531c0894),
original generator source, and original generator fingerprint. Exact generated
relative source closure: 102 core and 104 normal F256 ARM leaves; only intended
original.rs and generator.rs differ after generated path rebasing.
No production edit, package/default, additional active engine, save migration,
owner cap, stamp, codec, inventory, disk CAS/fsync/readback/ACK, user data,
assets, or JNI signature change. All input histories are synthetic original
local finite demo fixtures and fixed stock.

## Causal target and exact candidate

The prior actual selected F256 profile showed full section materialization
consumed most CPU for empty/sparse verify and explicit saves (e.g. 54 full
sections/221184 generated cells for actual save, 85–94% CPU fraction).
results/baseline-codegen.txt captures actual plain original x86_64 compiled
generic materializer's scalar loop: call base then guard known material and
loop to 4096, and actual noncorridor base two coordinate hash multiplies,
XOR and modulo-3 arithmetic. Repeated column derivation wasn't eliminated by
that compiler. No hardware instruction count is inferred.

Mechanically factor exact pinned scalar terrain source X/Z-dependent prefix
into TerrainColumn {bx,bz,height,corridor} (four bytes), retaining literal
original Y material rule. Scalar callers still compute one column and apply
the same rule to Euclidean Y residue. No alternate terrain semantic law.
In specialized section materialization derive 256 immutable column plans
once (1024B logical scoped stack, no heap). Check signed section bounds then
identity, search exact sorted local overlay, prevalidate every relevant
authored base under the same column calculation before any output write.
For in-bound section Y, (16*k.y+local_y).rem_euclid(32) =
16*k.y.rem_euclid(2)+local_y exactly. Height min12/max16, upper protrusions
at most +4: residue <10 always material3 and residue >20 always air0.
Fill these exact uniform planes directly; compute other planes with same
rule and map each material through unchanged caller-provided u16 table;
apply exact validated authored entries. No height approximation, loss of
cells, hidden flattening, unsafe indexing, shape shortcut, or bypass of
generic Delta validation. Generic arbitrary-generator API remains untouched.
Generator compatibility fingerprint and all persisted bytes remain identical.
Late invalid authored base and wrong generator leave the output unchanged.
Literal independent old scalar source is extracted test-only before
refactor; not another gameplay engine.

## Actual measurement and decision

Same locked Rust1.97 release flags/CPU thread-clock/wall definitions as
finite-materialize-direct. Actual finite route includes open, complete verify,
signed shift, no-op explicit save, and actual successful named craft and
stamped paid placement followed by changed save CAS and readback. Four authored
histories: empty, 96 local sparse removals, 3683 local dense removals,
16383 remote max-minus-one removals. Timed direct case 32 repetitions x18
sections (576 complete section outputs). Process startup, initial fixtures,
and independent complete post-timing validation excluded. Actual C+A trace
and allocation counts separately, not acceptance clocks.

- Fresh counted A/C24 rows each, exact logical material calls/overlay counts/
  cells, all heap requested count/cumulative/peak, exact digest and paired
  wire lengths. Direct already zero heap. Logical generated cell count
  represents complete validated output, not actual terrain helper call count.
  Counted exploratory direct materializer CPU C/A .135–.180; do not use these
  traced ratios as uninstrumented acceptance results.
- Fresh plain uninstrumented balanced AC/CA CPU8 and5 tmpfs raw 2304 operation
  rows/384 pairs/96 summaries (eight balanced groups x3 repetitions per arm).
  **All48 paired CPU and all48 paired wall medians improve.** Direct CPU
  paired ratios .215–.265 (73.5–78.5% lower); empty/sparse resident verify
  .047–.177; actual cold opens .469–.563 empty/sparse; actual changed empty
  save .165/.241, sparse .275/.517, dense .727/.797, remote .846/.929.
  Absolute example CPU8 empty direct 10.397 ms -> 2.436 ms pooled medians;
  empty actual changed save 1.720 ms -> .412 ms; remote changed
  23.122 ms ->21.570 ms. Not full app startup or FPS.
- Tail caveat: grouped P90 >1 for 10/48 CPU and 9/48 wall. Worst CPU5 remote
  verify 3.120 paired CPU/3.168 wall; dense direct CPU8 P90 1.977 despite
  much improved median. Pooled operation P95 worsens in 5/48 CPU and 6/48
  wall. Shared-cloud clocks and short samples noisy, no discarded outliers.
- Actual block-backed ext4 CPU8 and5 512 rows/128 pairs/32 summaries,
  eight balanced groups x2 repetitions, real fixed fsync/CAS/readback
  sequence unchanged. All16 CPU medians improve; 15/16 wall medians
  improve (one remote changed 1.005). CPU P90 adverse5/16, wall7/16.
  Worst 2.333 CPU8 dense noop /11.598 CPU8 empty changed wall (fsync,
  scheduling and shared backing variation are not attributable to the
  materializer alone); pooled P95 adverse3/16 and4/16. Not Android storage.
- Outside-specialization fresh controls384 raw/64 balanced pairs/16 summaries:
  actual scalar terrain and checked base each 64 x16384 arbitrary signed
  queries (same literal digest), and actual read-only controller open/drop
  x16 or signed shift x16 with exact independent literal final owner cells
  and pose. Paired CPU medians CPU8 scalar .974, checked base .974,
  actual RO-open 1.040, shift .922; CPU5 scalar 1.013, base 1.021, open
  .988, shift 1.030. Crossed near-noise effects, no systematic same-direction
  median regression across both affinities; all eight grouped P90 >1 in
  both clocks (worst1.425/1.426); pooled P95 no regressions in these eight.
  The outside path is **not** established faster; proof of its exact outputs
  and independent no-large-systematic-median-regression observation only.

Ratios are within-pair median(C)/median(A), summarized across pairs by median
and nearest-rank P90. Raw records include order, all timing and oracle
fields, summaries also pooled operation median/P95 and pair wins. These are
real local CPU/data operations, not physical handset/ARM execution, battery,
display or whole-game output. Column C is a promising isolated option for
a separately authorized test build with exact original A retained as control/
fallback, but do **not** change the shipped default on this noisy tail
evidence. No APK generated here.

## Correctness/compiler scope

- Full actual A and C Rust suites 81/81 each. Actual independent literal
  old scalar all modulo residues/negative and positive anchors and full
  i32 random coordinates/seed: 1393216 comparisons each; independent
  literal scalar+authored overlay 1536 complete sections, 6291456 u16 cells
  each; prior generic signed/full local/sparse/distant/revert/refusal oracle
  1794 sections/7348224 u16 cells each and exact canonical MCC1 bytes.
  Exact wrong-generator/bounds precedence and late 4096th bad-base refusal
  preserve every sentinel. Existing actual durable/owner cap, crash cut,
  F256 crafting/stock, signed Y seams and actual Mesa render/reopen included.
- Actual candidate F256 JDK -Xcheck:jni original selected harnesses 1941 +
  1126 predicates, 12+9 exact Mesa RGBA8+D24 frames and accepted pbuffer
  swap receipts, same paired durable save/reopen stock/craft/edit/fault/
  tiny-cap cases. No physical display claim.
- Normal scoped F256 ARM64 API29 link A747088 B and C748424 B (+1336 stripped
  bytes, not whole installed native126 ABI), exact 26 JNI exports, 4x16KiB
  LOAD and nonexec RW GNU_STACK, exact same six dependencies, real EGL/GLES
  and file-store imports, no TEXTREL. These are scoped build/link/ABI proofs,
  not Android execution.
- Actual traced x86 materializer local prologue reservations A8264 B vs
  C2216 B excluding equal six register pushes. Actual normal ARM64 F256
  archive function prologue SP including saved registers A:96+4096+4096+
  160=8448 B; C:80+2144=2224 B. The logical plan is 1024 B and compiler
  may use additional temporaries. These are scoped emitted code stack
  reservations, not measured peak stack/physical RAM, RSS, PSS or VRAM.
  Requested heap already identical, never claim lower whole-process heap.

## Reproduction

From repo root, D=native-evaluation/finite-column-materialize, verified
locked Rust1.97, JDK21, NDK r27c API29 and Mesa tools, use fresh synthetic
build and temporary dirs, no user data. For each A/C use same commands as
finite-materialize-direct/README.md substituting this D, arm=A then arm=C,
with prepare.py "$OUT/$arm" core "$arm", counted/plain/test material_main.rs
flags unchanged. Also compile "$OUT/$arm/control_main.rs" with the identical
plain flags (no alloc/trace) to "$OUT/control-$arm". Run:

~~~sh
MATERIAL_ROOT=/tmp python3 "$D/measure.py" "$OUT/plain-A" "$OUT/plain-C" \
  "$OUT/plain.csv" 8,5 8 3
MATERIAL_ROOT="$OUT/ext4-synthetic-fixtures" python3 "$D/measure.py" \
  "$OUT/plain-A" "$OUT/plain-C" "$OUT/ext4.csv" 8,5 8 2 save-noop,save-edit
python3 "$D/measure-controls.py" "$OUT/control-A" "$OUT/control-C" \
  "$OUT/controls.csv" 8,5
bash "$D/build-finite.sh" host C "$OUT/host-C"
bash "$D/build-finite.sh" arm A "$OUT/arm-A"
bash "$D/build-finite.sh" arm C "$OUT/arm-C"
~~~

Use agreed isolated CPU affinities and verify ext4 synthetic fixture parent
first. Raw result CSV and source-only ABI/prologue/test evidence retained.
