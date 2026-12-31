# Experimental selective 3D mesh cache with exact streamed fallback

**Source-only; no production path, APK or automatic selection.** Previous full
3D cache study saved warm rebuild/upload work but retained the entire mesh
window (max sparse packed 5.44MB, checker packed 14.06MB). This experiment
makes low cache budgets explicit and does not drop geometry to fit them. It
keeps a single bounded temporary streamed VBO for all non-admitted sections.

## Exact algorithm and budget contract

`prepare.py` recursively pins the independently reviewed complete 3D cache,
compact shader/mesh, 3D Owner3D and its codec/registry/original face sources.
Only the fresh generated `packed_gl.rs` includes `selective.rs`. Both float24
and packed4 variants reuse exactly that original shader, full checked
section mesh, exact complete current `Signature` (center and all six actual
immutable neighbor stamps/presence, process owner and policy). Neither
probation nor spatial overlap is a cache-hit shortcut. A genuine hit requires
an identical full current signature. Pending staged data never visible. Empty
mesh can be cached. No unknown block coercion, omitted faces, frustum culling,
new asset/engine or changed rendering order, resolution, depth, anchor, quality
or owner admission/dirty semantics. One shared bounded scratch, cached VBO/VAO
per resident nonempty section, **one reusable streamed VBO/VAO** for all
non-admitted geometry. Both use same complete output geometry/draws as exact
uncached reference.

Two deterministic admission policies (not runtime adaptive):

- `Immediate`: when a rebuilt section fits resident entry and logical old+new
  GPU caps, publish it after successful upload; otherwise stream it.
- `SecondSight`: same admission checks plus exact full signature of a streamed
  miss from the previous **successful** frame. Two fixed small sorted signature
  Vecs (previous and next) of caller-limited size. For each streamed miss,
  capture the first bounded signatures in Frame key order into `next`.
  Successful completed frame advances prior probation; failed/partial frame
  does not. Empty records and full stamps included. No hash, no additional
  cell data, no probabilistic freshness. This history only gates admission,
  never establishes a reusable cache hit. First-frame all-cold owner streams
  all and seeds bounded probation, same signature can be admitted next frame.
  No dynamic LRU, arbitrary weight or preference for nearby visual geometry,
  and no internal automatic switch between policies.

In both, only exact resident signatures draw from cache. Cache budget or entry
exhaustion alone never fails a frame: builder generates exact mesh once, and
streams the same scratch instead. If a stale resident can't be replaced under
old+new cap, preserve it until successful streamed fallback, then remove
stale entry (it is never drawn as current); subsequent frame may admit anew.
No inside-frame eviction of unchanged entries to force admission. On changed
owner/window prune entries outside live owner/window (as original full cache);
new surviving neighbors still revalidate full stamps. Draw failures may retain
earlier successfully committed *exact* entries; failed/partial frame must not
be presented. Actual GL error poisons cache, no retry/reuse without explicit
lifecycle cleanup. Injected test-only upload abort proves old resident isn't
replaced and new names deleted; not intentionally inducing physical GPU OOM.

`SelectLimits` separates `max_sections` (up to392) from low `entries` (1..max),
probation capacity (0 immediate, positive bounded SecondSight), checked expanded
vertex limit, named CPU backing and logical GPU `resident_gpu_bytes`,
`stream_gpu_bytes`, `total_gpu_bytes`. Constructor checks sum resident+stream
≤total and overflow; reserves exact single selected scratch, resident metadata
and both probation Vecs (no growth/realloc during frame). Named CPU includes
object size and one staging cache entry, not total compiler stack, allocator
rounding/overhead, input owner, GL driver/VAO/program names/internal storage or
shader source compilation. `probation` stores exact `Signature` 424B each on
this host; metadata 456B per cached entry, current object+one explicit staging
entry 840B. Actual scratch for max147456 expanded vertices: packed589,824B or
float3,538,944B. Packed adds 576 once as exact uniform-source bytes.

**GPU checks before each upload**:

- admission: `resident_live + incoming` (including stale resident until
  successful upload) ≤resident cap, plus current stream live ≤total;
- fallback: `stream_live + incoming` ≤separate stream cap, and resident live
  plus these bytes ≤total. Retain one current temporary store while streaming;
  on a complete frame with no stream upload, clear its logical store.
- Maximum stream cap `2 * expanded_vertex_limit * stride` guarantees fallback
  holds any legal pair of old/next single-section stores regardless of resident
  admission, if actual mesh and GL otherwise valid. Smaller explicit stream
  cap can fail old+incoming (even when each separately fits); no silent
  quality cut or stale mesh, no error frame success. Resident=0 works via
  streaming for every nonempty geometry if stream budget is sufficient.

All byte arithmetic checked/bounded, prospective old+new totals recorded as
highwater. Logical live/current stores, not physical driver memory, bandwidth,
process RSS or hardware power. Deletion/reallocation may retain multiple stores
inside driver; never claim physical cap. Full cache's exact EGL `ContextToken`
+actual display/context+thread contract preserved; caller rotates lifetime
new token after loss/recreation, explicit destroy only on matching context,
abort stale cache on known loss. Numeric handle reuse not on its own lifetime
proof. Independent owner-payload QA budget remains a distinct scope; integration
must reserve both policies, not infer physical RSS. No autonomous adaptation.

## Exact gate

- `verify-selective.rs`: actual Mesa llvmpipe LLVM19.1.7 RGBA8 and original
  quantized D24 (160×120), **52 frames / 998,400 pixels per path** exact packed
  immediate, packed SecondSight, float SecondSight versus original float
  uncached, independent global `block_cell` exposure and BTreeMap model of every
  exact signature, admission/fallback/eviction/bytes/old+incoming highwater.
  Full 392-section radius3,height8 weighted sparse/empty, checker radius3,height1,
  signed/far ±30M and full Y-layer extremes, unsupported, vertical live edit,
  metadata acknowledgment, staged pending old view, committed/rapid shifts,
  foreign owner/policy/context/anchor and all original cameras. Even deliberately
  low resident 512KiB packed, stream bound 1,179,648B, eight cache entries and
  eight hot records maintain exact output.
- Resident cap zero, stream 288B for isolated real six-face packed block144B:
  repeated frames fallback exact, old+incoming peak288B. Stream144B allows
  first frame but next old+incoming cannot fit; explicit capacity failure,
  previous probation and store accounting unchanged. Two sections with
  stream144B cause actual partial frame failure after first streamed section;
  previous probation remains zero. 144B resident old replacement doesn't fit
  old+incoming; successful stream removes stale record; next can admit valid
  new geometry. Injected error after actual successful cache upload and before
  publish preserves old signature and deletes temporary handles, retry works.
  Real invalid GL enum poisons and refuses subsequent draw, verified exact
  context/lifecycle token and too-small CPU budget, vertex/total cap refusals.
- Initial verification's maximum observed logical combined old+incoming packed
  860,160B (float5,160,960B) with one stream + residents, not physical memory.
  No geometry dropped due low resident cap.

Khronos [OpenGL ES 3.0 specification](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.withchanges.pdf)
for buffer data, context, vertex attributes and object lifetime; [Android vertex
data management](https://developer.android.com/games/optimize/vertex-data-management)
for packed vertex data context. Source is our original exact engine experiment,
not a copied implementation or protected game assets. Cross-platform GL
behavior, physical memory/power and real phone timings require device evidence.

Android ARM64 API29 actual source cross-link Rust1.97 / NDK r27c for both float
and packed, both policies (not executed on phone), four PT_LOAD p_align0x4000;
real GLES3/VAO/buffer/integer attribute/draw/EGL imports, private compile probe
`opencore_mesh3_selective_probe` SHA256
`ced147ea0372ec2a7fbcd0d58d8f05f47fdf1567cecfe0d7178dc2337e62520d`.

## Measured selective budget tradeoff

Dot x86_64 shared host, Rust opt3/codegen-units1, Mesa software renderer with
2 workers inheriting affinity CPU6 then CPU7. No independent physical GPU/ARM
claim. Four balanced Williams orders per case/affinity: **72 quartets, 288
raw arm samples**, 208 actual sampled frames per arm (3,993,600 full RGBA/D24
pixels per arm exact), plus equal warm-ups. Same packed4 per-vertex shape and
GL shader for all timing arms. A existing packed streamed diagnostic; B low
Immediate; C low SecondSight; D previous full packed cache. Identical low B/C
caps resident **1,048,576B**, temporary old+incoming **1,179,648B**, total
**2,228,224B**, resident entries min(64,window section count). C probation
same count, B zero; both fixed147456 expanded vertex scratch. D full window
entry budget and 128MiB/6 logical GPU cap. `glFinish` inside measured renderer
region (not total app), readback exact comparison after each arm outside
measurement. Renderer initialization/scratch reserve, shader compile, owner
prepare/edit/save/stage/commit time excluded equally. `all-cold-max` switches
foreign real owner in previously warmed renderer, `cold-ramp` first three
frames after switch; other cases two warm-up frames per fresh owner (so C
can observe then admit), fixed camera or four original camera matrices.
Actual real edits/shifts between frames. Current thread CPU and completed wall,
not total worker CPU; paired median percentages are ratio within each group,
not isolated per-arm median ratio. Only four groups per affinity; noisy shared
host absolute times/individual tails retained, no P99/general device claim.

Paired **completed wall** median CPU6 / CPU7, negative faster:

| route | B/A immediate vs stream | C/A second-sight vs stream | C/B second vs immediate | D/A full vs stream |
|---|---:|---:|---:|---:|
| all-cold max392 | +5.7 / -11.2% | +4.1 / -2.1% | -1.5 / +2.5% | +2.7 / +0.7% |
| cold ramp max392 | -3.5 / -1.1% | -0.6 / -0.2% | -1.0 / +1.0% | -11.1 / -12.8% |
| warm max392 | -3.8 / -7.7% | -2.2 / -7.6% | +1.7 / +1.1% | -21.1 / -18.8% |
| camera movement 98 | -8.4 / -15.9% | -16.9 / -11.9% | -12.4 / +10.1% | -31.9 / -27.6% |
| vertical seam edit 27 | -2.2 / -25.4% | -4.8 / -10.3% | -2.1 / +3.2% | -0.8 / +0.3% |
| rapid XYZ shift 75 | +9.4 / +5.8% | +7.7 / +2.6% | -5.0 / -0.3% | +4.6 / +4.9% |
| horizontal shift 75 | -6.5 / +1.9% | +2.4 / +13.6% | +2.2 / +6.5% | +2.9 / +11.6% |
| warm checker 49 | +3.0 / -13.2% | -4.4 / -15.3% | -5.8 / -1.3% | -0.4 / -11.6% |
| warm empty max392 | -24.7 / -28.8% | -9.2 / -26.8% | +6.5 / +1.9% | -94.1 / -95.3% |

Warm max Immediate vs streamed completed wall 8/8 wins, main thread CPU
-1.1/-8.1%. SecondSight warm 7/8 completed wins, CPU -5.5/-5.0%. Both show
useful partial hit savings, but far less than full-cache warm work elimination.
Rapid shift both slower than plain stream; C avoids needless resident uploads
but still rebuilds/streams every section and incurs probation/lookup.
Horizontal shift C loses half of B's actual reusable hits and CPU +5.5/+15.5%
vs B (only one of eight paired CPU wins). Empty caches speed partial scan
work but reserve scratch/metadata even though diagnostic scratch zero. C/B
camera medians flip between affinities; individual worst paired penalties
and absolute times in summary/raw. No universal winner or runtime adaptive
threshold inferred.

### Exact geometry work

Counts per route per group (same both CPUs); all arms same draws/sections,
known/deferred/unsupported and full original pixels, not a lower-quality path.

| route | frames × sections | B hits / admissions | C hits / admissions | D hits | A upload bytes | B upload bytes | C upload bytes |
|---|---:|---:|---:|---:|---:|---:|---:|
| all-cold max | 1×392 | 0 / 64 | 0 / 0 | 0 | 5,442,696 | 5,442,696 | 5,442,696 |
| cold ramp | 3×392 | 128 / 64 | 64 / 64 | 784 | 16,328,088 | 14,565,096 | 15,446,592 |
| warm max | 3×392 | 192 / 0 | 192 / 0 | 1,176 | 16,328,088 | 13,683,600 | 13,683,600 |
| move vertical | 4×98 | 256 / 0 | 256 / 0 | 392 | 4,647,168 | 1,663,872 | 1,663,872 |
| seam edit | 4×27 | 80 / 28 | 80 / 0 | 80 | 1,394,688 | 475,488 | 475,488 |
| rapid XYZ shift | 3×75 | 0 / 192 | 0 / 0 | 0 | 3,123,288 | 3,123,288 | 3,123,288 |
| horizontal shift | 3×75 | 36 / 156 | 18 / 18 | 36 | 2,865,360 | 2,403,624 | 2,632,080 |
| warm checker | 2×49 | 6 / 0 | 6 / 0 | 98 | 28,127,232 | 26,419,200 | 26,419,200 |
| warm empty | 3×392 | 192 / 0 | 192 / 0 | 1,176 | 0 | 0 | 0 |

Actual rapid XYZ shift C streamed all225 sections, zero new admitted VBOs
vs B192 fresh resident admissions/full225. Because exact complete neighbor
stamps change, no reusable hot proof. This reduces resident VBO churn and
ends with resident logical0 on C vs946,008B B, but **same total upload bytes**;
not a real driver memory allocation count/guaranteed speedup. Seam edits C
streams changed seven per frame (rather than repeatedly allocate replacement
resident VBOs) and exact hits80; horizontal shift C lower churn but fewer
hits and more upload. C has no evidence of universally faster adaptation.

### Actual low-cap memory/work

Both low paths logical cap2,228,224B, observed max **1,431,552B** across both
CPU routes, same old+incoming budget verified separately for each resident
and stream and total. D full cache deliberately not low-cap; A only one
streamed store and can have much lower memory. Example exact retained named
CPU + logical GPU peak (peak over current and earlier same-route warm-ups,
not physical driver residency):

| route/arm | CPU scratch | CPU named cache scope | resident live | stream live | combined old+incoming logical peak |
|---|---:|---:|---:|---:|---:|
| warm max A | 32,768 | n/a | 0 | 12,024 | 33,072 |
| warm max B | 589,824 | 619,848 | 881,496 | 12,024 | 914,568 |
| warm max C | 589,824 | 674,120 | 881,496 | 12,024 | 914,568 |
| warm max D | 589,824 | 769,264 | 5,442,696 | 0 | 5,442,696 |
| checker A | 524,288 | n/a | 0 | 282,624 | 577,536 |
| checker B | 589,824 | 613,008 | 854,016 | 282,624 | 1,431,552 |
| checker C | 589,824 | 654,560 | 854,016 | 282,624 | 1,431,552 |
| checker D | 589,824 | 612,856 | 14,063,616 | 0 | 14,063,616 |
| empty A | 0 | n/a | 0 | 0 | 0 |
| empty C | 589,824 | 674,120 | 0 | 0 | 0 |

Warm max low peak is 83.2% lower than full-cache GPU logical peak, checker
89.8% lower. It is still materially **higher** than pure streamed diagnostic
GPU peak; not lowest-memory solution. Packed SecondSight history costs
54,272B for64 signatures×2; with checker49 this means C CPU named scope even
exceeds D (though D GPU logical much greater). A raw `cpu_named=0` means cache
scope not applicable, not zero CPU process/object memory. A scratch measured,
caches pre-reserve maximum. Both low and full retain same 576 uniform-source
bytes. GL object counts/resident VBO names measured from own records only;
stream temporary VBO exists even if empty; driver memory/padding unknown;
bench arms coexist for comparison, not production totals.

**Decision:** retain explicit bounded selective-fallback design as source
candidate for future real-device or same-scene policy; proof of exact safe
fallback is valuable, not an automatic performance policy. Immediate gives
simpler/no probation overhead and stable warm max benefit, SecondSight reduces
cold/rapid-churn resident uploads but can lose real horizontal hits, adds
memory and has mixed wall gains. Neither is universal default. No production
edits, no APK, no claims of phone FPS, physical memory, battery or power.

Reproduce with pinned available toolchain in fresh dirs:

```sh
RUSTC=/path/to/rustc CPU=6 ./run.sh /tmp/new-select6
RUSTC=/path/to/rustc CPU=7 ./run.sh /tmp/new-select7
# Copy each host.csv into results/host-cpu{6,7}.csv.
python3 summarize.py results > results/summary.csv
RUSTC=/path/to/rustc NDK_LLVM=/path/to/ndk/llvm/bin ./run-arm.sh /tmp/new-arm
```
