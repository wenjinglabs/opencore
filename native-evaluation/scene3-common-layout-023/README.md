# Source-only common 3D optional-editor layout trial (.23)

**Rejected for automatic production adoption.** Current .23 remains the
exact separate-archive native build. The previous common-module experiment
also remains source-only. This is a follow-up to that common experiment,
not a new renderer, new gameplay owner, F256 addition, or old/new
application migration. Existing old NWP1 finite JNI is retained among the
100 exports. No additional F256/FiniteScene3D, diagnostic allocation
instrumentation, or test JNI exports.

## Mechanism and proof boundary

The original common source used `OwnedWorld.editor: Option<EditState>`
whose None still reserved 232 bytes of inline space. EditState holds the
exact SWD2 Delta (identity, revision, sparse vector and limits), last
stamped edit receipt and saved revision. With alignment and containing
layout, common read-only OriginalSession was 1064 bytes vs original
read-only 824 bytes. No editor was actually allocated in read-only mode.

The isolated candidate replaces only this optional inline field with
`Option<EditBox>`. EditBox privately owns a thin safe boxed one-element
array and implements ordinary Deref/DerefMut. Constructed only for the
actual editable world: exact fallible Vec::try_reserve_exact(1), confirm
capacity1, push state, convert the exact-sized Vec→Box<[EditState]>→
Box<[EditState;1]>. No unsafe pointer operations, no clones, no second
editor or data owner, no capacity growth, no allocation on read-only
construction. All old edit/receipt/overlay functions are unchanged except
one as_deref_mut to preserve disjoint field borrowing. Same controller,
same collision/storage/mesh/GL and SWD2 formula, policy, wire, CAS and
physical EGL lifecycle. Failure of this new allocation is explicitly
`TransitionError::Budget(BudgetError::Allocation)` (existing JNI budget
status), before publishing any editable world. The allocation currently
precedes final WindowSession owner/pose validation; if that exact new
request fails, allocation refusal could take precedence over a later
invalid owner/pose error. Normal invalid-input checks and their output
are unchanged, and failure releases owner/editor. Actual create validates
Game before store namespace publication; actual reopen still may
read/synchronize existing authoritative bytes first as in prior source.
No claim of identical behavior under newly introduced OOM.

`prepare.py` pins and verifies exact approved common source manifest
2dd8684aa934cf7ff947be57007e423b4af39cb392793945abeef1f473e15ea9
and its complete 272-leaf original closed native source. Generates the
exact reviewed common baseline, copies it, then changes only the two
generated leaves `session_scene.rs` and `editor.rs`; 83 other full A
leaves and 67 closed B leaves identical after only scratch path rebasing.
`editor-holder.rs` is the tiny new helper. Generated normal Rust source
does not include allocator or test hooks in this directory.

## Actual requested memory and target object layout

Measured single-thread host System allocator requested layouts, plus
actual AArch64 compile-time object symbol dimensions; both target and
host inline measurements agree. No physical ARM execution.

| Named size | Common baseline | Compact | Difference |
|---|---:|---:|---:|
| OriginalSession (includes WindowSession) | 1064 B | 840 B | −224 B |
| WindowSession (includes Game) | 872 B | 648 B | −224 B |
| Durable (includes OriginalSession) | 1424 B | 1200 B | −224 B |
| Option editor | 232 B | 8 B | −224 B |
| EditState itself | 232 B | 232 B | 0 |
| Read-only JNI Mutex<State>, static | 1752 B | 1528 B | −224 B |
| Editable JNI Mutex<State>, static | 3056 B | 2832 B | −224 B |
| Read-only OriginalSession heap requests, live | 149376 B | 149376 B | 0 |
| Editable empty OriginalSession heap requests, live | 149376 B | 149608 B | +232 B |

Nested object sizes are **not additive**. Compact read-only Session still
16 bytes larger than the separate canonical read-only original 824 B.
For an individual actual editable Session or Durable, inline + requested
holder is **8 B larger** than common inline baseline. For both already
existing route static mutex regions, their total named dimensions shrink
448 bytes, and if the editable holder is live the named net saving is
216 bytes. These static and heap sizes are not actual mapped/dirty pages,
allocator overhead/resident process memory/VRAM, or endorsement of both
owners active at once. Actual owner payload/metadata/caps unchanged.

Host measured read-only 75 alloc calls, 2 reallocs, requested peak
150548 bytes, live149376; all exact both. Actual editable empty 203→204
alloc calls, 121 reallocs both, requested peak150548 both; loaded 512
entries (inherited exact 10240 B delta backing) same additional live
232 B/one allocation. Peak here includes temporaries inside actual
constructors after initial registry/delta setup only; requested bytes
not usable size/RSS and not whole application. Actual one-element holder
direct allocation proof exactly one 232-byte request, zero realloc,
actual constructor comparison excludes unchanged ephemeral policy
validation requests. Direct actual WindowSession new editable allocation
failure injection before publication returned exact budget error and
released all requested owner memory; normal invalid pose also dropped
all and successful readonly/editable drop returns initial live count.
These are independent host allocator probes, not production allocator
replacements.

## Exact native link and correctness

| Normal native ARM64 API29 DSO | File bytes | SHA256 |
|---|---:|---|
| Frozen canonical .23 | 1456488 | 8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1 |
| Previous exact common baseline regenerated | 1321232 | 04112e2e44763dd4e2c29098383122ffb7b2716e5a8d982895e178da5dc3a50a |
| Compact trial freshly generated full A/closed B | 1320448 | aa5082811ad4c98283d9132a6cc3d0c632ef1a2e576a5e9c774ca0b1a48ea23a |

Additional compact benefit only **784 file bytes (0.059%) vs common**.
Common+compact vs canonical −136040 bytes (−9.34%) native file size,
not process memory. A/B actual compact module archives byte-identical
SHA c969e02b151f150acdd4909ae10da0ad90af0b74bcf6bda093860462f8b9eb35,
actual complete DSO A/B byte-identical with same100 JNI exports, same
six dependent DSOs, four 16KiB-aligned PT_LOAD, nonexec GNU stack and
no TEXTREL. Both links reuse exact canonical first three archives that
the previous common study freshly rebuilt and byte-proved from its
closed B. This trial independently regenerates and compiles only the
common candidate module from full A and exact closed272-leaf B (does
not falsely claim to rebuild the unchanged three old archives again).

Actual combined host DSO SHA
16c049c9349fc2478cc61bd7b493a623bbb917e0883074d6eb2fd6d7357bf757:
same prior complete gates including old 36+31 native tests, all old
typed/NMOD/creative/slot/2D streaming JNI tests, original NWP1 actual
two-JVM finite gate, editable SWD1 actual 1830 + child281 and independent88,
old parked isolation. Same-JVM common RO3D+D224 actual gates
74158 (18 exact RGBA/quantized D24 frames345600 pixels) + independent184
+ default2709/6 actual accepted pbuffer swaps. D224 37912 (24 exact frames
460800 pixels, 20 accepted pbuffer swaps/384000 exact pre-swap color,
four child abrupt exits) + independent4034 (same exact three-profile
57600 pixels, cumulative count41946) and actual same-JVM SWD2 edit/save
while old SWD1 and RO3D parked, previous exact CPU/info/file bytes/
pixels/VXL unchanged. Additional actual editable Rust suite **57/57**:
full-cap budget refusal, actual negative-Y seam edit/save/reopen,
partial ACK/fault exact old/candidate reconciliation, real process cuts,
actual same original renderer and independent baseline 5 RGBA8/
quantized-D24 frames/96000 pixels per format. Prior separate fixture JVM
scope retained as explicitly discussed in earlier common source result.

Direct literal byte-stream comparison:
- RO 100000 controls/32 complete signed far windows, every pose and
  complete sampled view/stamp/cells, 28,312,152 B equal to common **and
  the pinned exact original read-only trace**.
- Editable 100000 controls, 20,000 actual successful alternating
  ray removes/placements (pose preserved exactly), 32 complete signed
  far region transitions with 768 nonempty saved-fixture delta records,
  32 loaded nonempty constructor/drop cases. Exact digest not used as
  sole oracle: four cmp traces total **61,294,912 B** byte-identical,
  including emitted real pose, stamps, revision, receipt, complete
  sampled resident cells and exact canonical SWD2 bytes. No synthetic
  save acknowledgment in these raw CPU workloads; real disk tested
  separately above. Trace data itself stays scratch; hashes/source
  and small evidence retained. No private/user save data.

## Paired CPU latency: reject candidate

Actual 288 balanced AB/BA complete bounded host thread-CPU/wall workload
pairs: six workload classes ×12 pairs ×4 pinned logical CPUs (5,7
first; 1,8 repeat). Two actual binaries per read or editable case,
same compilation options/test workload/count/digest/caps/stockless
creative policy. Timed RO hot 60000 controller controls, cold12 actual
window stages. Editable hot same60000 controls; 10000 actual successful
alternating ray edits;12 complete far stages with fixed valid saved
delta;12 full constructor/drop with nonempty valid generated delta.
Loaded bootstrap outside timed intervals except explicit create/drop.
No disk or GL included in these timed CPU cases. Exact full raw and
summary CSVs preserved. First run overlapped the separate functional
compile/tests; repeat after their completion; shared cloud frequency
and contention still variable. Both runs disclosed, no cherry-pick.

Cells below show paired median CPU B/A / paired nearest-rank P90 B/A
(smaller better). These are ratios of complete synthetic workload
timings, **not** per-frame P99, thermal, or power estimates.

| CPU | RO control | RO far | Editable control | Editable ray | Editable far | Editable create/drop |
|---:|---:|---:|---:|---:|---:|---:|
| 5 | 1.118 / 2.424 | 1.250 / 1.597 | 1.146 / 1.406 | 0.953 / 1.801 | 0.785 / 1.180 | 1.031 / 1.397 |
| 7 | 0.992 / 1.109 | 1.122 / 1.467 | 0.973 / 1.354 | 1.059 / 1.701 | 0.947 / 1.224 | 1.004 / 1.620 |
| 1 | 0.990 / 1.320 | 1.002 / 1.229 | 1.107 / 1.262 | 0.939 / 1.225 | 0.982 / 1.163 | 0.994 / 1.222 |
| 8 | 0.901 / 1.438 | 0.981 / 1.198 | 1.083 / 1.437 | 0.775 / 1.331 | 1.056 / 1.252 | 1.015 / 1.416 |

Read-only cold first two medians +25.0%/+12.2%, repeat near flat; editable
controls regressed on three of four affinities; actual ray medians
sometimes faster but repeat loaded far mixed and create/drop near flat
or slower. All 24 paired CPU and wall P90 ratios >1, up to 2.42x CPU;
strong variability means this is not proof of a universal slowdown
but **fails no-regression admission**. Given at most 224 bytes per
inline object and +8 B combined individual editable object/requested
holder, no robust net memory/performance case. Keep the canonical .23
native/old UI unchanged; no automatic adoption even into common trial.
If phone measurements later justify code sharing, re-evaluate with
same-scene true ARM timings and physical device memory; this boxed
layout is not a default recommendation. Do not substitute a broader
source rewrite or lower quality based on these host ratios.

## Reproduction and scope

Exact previous immutable .23 stage required, with its prior native
source/archive/host fixture manifests; verified Rust 1.97, JDK host,
Android NDK r27c. All scripts read stage, write only separate scratch:
- `build-arm.sh` full/closed candidate module builds, exact A/B prior
  common digest and DSO export/ABI equality.
- `build-host.sh` same one combined DSO full preexisting regression gates.
- `run-rust-tests.sh` actual existing57 fault/edit/IO/core tests.
- `run-layout.sh` standalone measured requested allocations/drop/failure
  and actual AArch64 object symbols; helper code appended only to
  this separate proof tree, never normal native build.
- `run-ro-exact.sh` original canonical read-only trace equality.
- `run-bench.sh` literal exact editorial traces then timed six-workload
  default CPU5,7. Same resulting binaries additional pass
  `BENCH_CPUS=1,8 BENCH_PAIRS=12 python3 bench.py PROBE_OUT REPEAT_OUT`.
- Raw source-only proof table/CSV/hash files in results.
No generated APK, native binaries, raw world/trace files, user data or
new production changes. No Android display/phone runtime/FPS, battery,
power loss, Minecraft/Java compatibility or PSS claim.
