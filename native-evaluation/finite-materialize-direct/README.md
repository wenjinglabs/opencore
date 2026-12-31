# Direct original finite materialization (isolated; rejected default)

This investigates the exact selected .25 separate native F256 route (also
retained by the current preview), not Minecraft Java gameplay. No production
source, default, save format, renderer, owner limits, stamp/ACK, store CAS,
fsync, rename, recovery, inventory, or JNI behavior changed. The comparator
preparation pins all 331 selected source leaves against the original manifest
SHA256 5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d.
The core source closure has 98 generated files and only the intended
`generator.rs` difference after rebasing the generated-tree paths. All input
worlds are authored synthetic original local demo data; no user save, Minecraft
asset, mod code, JNI production DSO, APK, or generated binary is distributed.

## Baseline operation profile and candidate

`results/baseline-profile.csv` is the initial exploratory counted actual
selected F256 facade probe. It uses exact legitimate 8-slate authored histories:
empty, 96 sparse local destructive removals, 3683 dense local removals, and
16383 remote removals (max-minus-one, out of the current resident window).
Actual changed save uses the existing named recipe and one successful stamped
paid ray placement, then explicit exact CAS/authoritative disk readback and
resident-ACK. Noop save, open, resident verify, signed shift, and direct
32 x 18-section materialization all run the actual source path. Fixture
construction, disk seeded setup, validation after the timed operation, and
strict close are outside each measured operation; use the raw details and
absolute CPU/wall numbers rather than inferring a whole-game speed change.

Original generic `Delta::materialize` validates section bounds, generates
4096 raw bytes under the exact fixed generator, validates and applies the
relevant authored overlay, returns the array and maps it to 4096 u16 raw
registry IDs. Exact per-call tracing showed the generator/direct materializer
accounted for about 94% of empty noop-save CPU (1.431 of 1.523 ms), 85% of
empty changed-save (1.363 of 1.605 ms), 86% of sparse changed-save
(1.777 of 2.075 ms), and about 99% of resident verify. Empty/sparse open
materialized 54 sections, 221184 generated cells. Dense and remote changed
save fractions fell to 30% and 7% respectively. These are causal exploratory
observations, with clock/atomic trace overhead; not paired acceptance results.

Candidate B specializes **only** the pure original generator path: checks
the exact same signed section bounds and exact generator identity, searches
the same sorted private Delta range, revalidates every relevant authored
base before any output write, then maps untouched contiguous gap runs directly
to the same u16 IDs. Edited cells' original base was already computed exactly
once in preflight. The unchanged sole terrain function always emits 0..7 for
validated coordinates; coordinate arithmetic is bounded even at signed
extremes. The generic Delta code and validation of other arbitrary callers
are unchanged. Additional impossible-private-state guards fail closed. No
unsafe indexing or mutable alias. No extra metadata, retained table, heap,
or buffer. Exact wrong-identity/bounds precedence and late wrong authored-base
failure leave prefilled output unchanged. It eliminates the logical [u8;4096]
result and second mapping loop, not material/overlay validation.

Fresh profiled A/B each 24 rows in `results/counted-*.csv`: same logical calls,
entries, generated cell counts, final oracle digests/wire bytes, all successful
requested Rust heap counts, cumulative requests and incremental peaks exactly.
The direct path was already zero heap; no heap reduction. Named traced x86_64
function local prologue reservations (excluding equal 6 register pushes)
8264 B A vs 232 B B. The plain A materializer was inlined independently; do
**not** interpret traced codegen as uninstrumented whole-stack high-water,
PSS, mobile memory, or measured ARM stack consumption.

## Acceptance result: no default

Fresh uninstrumented plain (no material trace or counted global allocator)
AB/BA on agreed logical CPU1 and8, tmpfs, eight balanced groups with three
repetitions per arm (2304 raw operation rows/384 groups/96 summaries).
The operation-local thread CPU and wall clocks exclude process startup and
fixture construction. Paired ratio = median(B samples)/median(A samples)
within each paired group; summarize across groups using median/nearest-rank
P90, and also retain pooled operation median/P95 and wins. All exact oracle/
wire/operation fields match. Noise is substantial, especially short controls.
Direct materialization regressed all eight CPU medians (B/A paired median
1.093–1.582); resident verify had some faster medians but unstable tails.
15/48 CPU and 19/48 wall case medians regressed; grouped P90 >1 in 44/48 CPU
and 46/48 wall. No universal benefit. Separate actual block-backed ext4
CPU8 save/noop sweep: 256 raw rows/64 pairs/16 summaries; 6/8 CPU and 4/8
wall medians regressed, all 8/8 grouped P90 in both clocks regressed.
Keep the original path. No CPU/full-game FPS/power/real phone claim, no ext4
result extrapolation to Android flash, no automatic adaptation.

## Correctness and compiler gates

- Fresh A and B full actual core suites 79/79 each, including existing actual
  EGL Mesa scene + paired reopen/craft/place, all cap/refusal/cross-process
  cuts, and 1794 complete specialized/generic section oracle outputs each
  (7348224 exact mapped u16 cells, literal canonical MCC1 byte parity).
  Signed extrema/seams, six arbitrary seeds, 4096 local edits, sparse/distant,
  arbitrary caller u16 map, reverting edits, invalid section/generator,
  4096th wrong authored base and untouched sentinel tested.
- Isolated actual candidate F256 JDK -Xcheck:jni with selected prior two
  independent harnesses: 1941 + 1126 predicates, exact actual Mesa RGBA8/D24
  frames and accepted pbuffer swap receipts, same signed/craft/stock/disk
  state/reopen and tiny-cap refusal. No visible Android display.
- Normal isolated candidate and baseline ARM64 API29 DSOs, exact same 26
  dynamic JNI exports, 4x16KiB LOAD, RW/NX stack, six same dependencies and
  actual pair-store/EGL/GLES imports, no TEXTREL. A 747216 B, B 748816 B
  (+1600 B scoped stripped ELF, not installed .25/.26 full126 DSO). Generated
  path/build hashes are from this exact comparison only. ARM cross-link and
  ABI, not ARM execution or performance.

## Reproduction (in the same repository with verified toolchain)

From repository root, use absolute paths into fresh local synthetic build/
fixture dirs (never a user data directory). `D=native-evaluation/finite-materialize-direct`.
Set `RUSTC` to locked Rust1.97; `JAVAC`, `JNI_INCLUDE`, and `NDK_LLVM` to
existing verified host JDK and NDK r27c tools. For each A/B:
```sh
python3 "$D/prepare.py" "$OUT/$arm" core "$arm"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings \
  --cfg material_profile "$OUT/$arm/material_main.rs" \
  -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$OUT/count-$arm"
"$OUT/count-$arm" > "$OUT/counted-$arm.csv"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings \
  --cfg resident_plain "$OUT/$arm/material_main.rs" \
  -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$OUT/plain-$arm"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings \
  --cfg resident_plain --cfg service_fault --test "$OUT/$arm/material_main.rs" \
  -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$OUT/tests-$arm"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 \
  MESA_SHADER_CACHE_DISABLE=true "$OUT/tests-$arm" --test-threads=1 --nocapture
bash "$D/build-finite.sh" arm "$arm" "$OUT/arm-$arm"
```
`bash "$D/build-finite.sh" host B "$OUT/host-B"` runs the actual B JNI gates.
Use isolated agreed CPUs and matching no-concurrent-timing conditions:
```sh
MATERIAL_ROOT=/tmp python3 "$D/measure.py" "$OUT/plain-A" "$OUT/plain-B" \
  "$OUT/plain.csv" 1,8 8 3
MATERIAL_ROOT="$OUT/ext4-synthetic-fixtures" python3 "$D/measure.py" \
  "$OUT/plain-A" "$OUT/plain-B" "$OUT/ext4.csv" 8 8 2 save-noop,save-edit
```
Create the empty ext4 fixture directory first and verify backing filesystem.
Raw measured results and scoped source/host/ABI proof are retained here;
reports are not installation artifacts.
