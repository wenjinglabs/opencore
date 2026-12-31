# Streaming original cube world: same-controller bounded GLES3 host proof

**Status: isolated source-only experiment. Not in the current Android APK or a
second gameplay engine.** This joins the existing signed-section prototype
(the mechanically derived **same** `Game<W>` controller and the existing
`section-payload-owner` committed-window owner) to a renderer of a bounded
original synthetic cube policy. No downloaded assets, JVM, Java mod execution,
external Minecraft resources, general MC import, survival or full modpack
compatibility. No persistent streaming world store or automatic load/teleport.
This is a demonstration of actual controlled gameplay + derived rendering, not
an estimate of game FPS on a phone.

## Geometry and resource ownership

- The exact registry fingerprint and canonical extensions bind original air,
  six original colors and the approved opaque amber tile
  `native_demo:amber_tile\tfinish=matte`. Raw numeric IDs are registry-local;
  unrelated built-ins or extensions **never** become an approximate cube.
  Unsupported blocks are collision/ray barriers in the controller, counted but
  not rendered here. A face is emitted only against loaded **known air**;
  unknown/missing or unsupported neighbors create deferred faces, not exposed
  surfaces. A blank rendered area therefore is not proof of air. One signed
  section layer, no assumed Y neighbor/sky; six original shade constants and
  exact six ordered vertices per unit face (no greedy merge in this experiment).
- Retain immutable resident center/neighbors for a synchronous section build.
  A cache entry is keyed on complete center stamp, all six optional neighbor
  stamps, and exact palette/registry fingerprint; re-edit, leave/re-enter, or
  changed boundary availability evicts stale geometry. Current owner is the
  sole payload authority; the renderer cannot edit it. Negative coordinates
  use the existing Euclidean section mapping. Local vertex positions 0..16;
  derive anchor offsets as integral (section - frame center)*16 before f32.
  For overlapping rebases, unchanged geometry is reusable without ever
  subtracting enormous f32 world coordinates.
- GLES3: one shared program, one color/depth clear, original fragment/vertex
  color math plus a section-local offset uniform; one draw per nonempty
  section. Cache contains only derived GPU buffers + bounded metadata; no
  retained full-world CPU vertex array or duplicate gameplay payload. At most
  49 sections (radius3), at most configured entries and 8 MiB **logical**
  cached vertex payload. Scratch and transient GPU buffer each bounded by
  147,456 vertices ×24 B = 3,538,944 B maximum (caller can lower scratch limit).
  Metadata reserved once and included in memory reports; actual allocator,
  GL driver allocations/retired storage and process PSS are not inferred from
  these counts. Tests use radius2 and 4 MiB rich cache; low budget admits two
  sections and 96 KiB. Empty sections can cache metadata without a vertex
  buffer. Deterministically retain valid entries until they leave/invalidate;
  stream every uncached known section with the same scratch/transient buffer.
  There is no adaptive admission claim, no silent truncation or omitted geometry.
- Context-bound, !Send resource object. Only draw/destroy in its owning EGL
  display/context; after loss/destroy/recreate, **caller must abandon old
  object and construct new**, never delete obsolete names into the new
  context. Opaque EGL handles can recycle; pointer comparison is *not* a
  lifetime/generation proof. No Drop GL. A capacity/allocation/GL failure
  returns an error (a partially rendered frame is not success and must not
  be presented). Failed uploads reset logical usable vertex count; physical
  driver memory after GL failure is unspecified.
- Window movement/teleport is explicitly validated by the existing controller,
  old dirty/pinned/incomplete inputs cannot silently switch. This is one
  horizontal loaded window with a one-layer bounded interior, not an
  unlimited multi-height terrain engine. The renderer receives a complete
  committed session only; it does not stage disk payloads or maintain saves.

## Reproduce (host and compile-only ARM64)

Using the verified Rust 1.97.0 compiler and Mesa ES3 EGL on x86_64 Linux:
```sh
export RUSTC=/path/to/rustc
./run-mesh.sh /tmp/stream-mesh
./run.sh /tmp/stream-egl
./run-review.sh /tmp/stream-review
CPU=6 ./run-bench.sh /tmp/stream-bench6 > /tmp/bench6.csv
CPU=7 ./run-bench.sh /tmp/stream-bench7 > /tmp/bench7.csv
python3 summarize.py /tmp/bench6.csv /tmp/bench7.csv
```
Host EGL scripts use surfaceless Mesa llvmpipe, 160×120 offscreen RGBA8 and a
sampled, quantized D24 depth readback, two software raster worker threads,
shader cache disabled. `verify.rs` uses an intentionally independent
cell/color/corner reference in `reference.rs` and QA-only flattened renderer
for a per-pixel oracle. Neither flattening nor synthetic fixtures are required
by the candidate renderer's draw method. `mesh-verify.rs` compares bit-exact
ordered local vertices and stats on empty/solid/cavity/unsupported/checker/
sparse/dense/random patterns across signed coordinates and checks capacity
bound failures and policy fingerprints.
```sh
export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
./run-arm.sh /tmp/stream-arm
```
ARM64 API29 cross-linked actual controller+resident owner+section renderer
as a single probe DSO with real EGL and GLESv3 symbols and four 16KiB-aligned
PT_LOAD segments. The probe is intended only as compile/link evidence for
this experiment, not an installable APK and not invoked on any ARM device.
Inputs and source SHA-256 listed in `results/source-sha256.txt`.

## Observed correctness and memory

- 252 builds, 3,439,494 bit-exact ordered local vertices; no unexpected
  registry mapping. Known faces 573,249; deferred 130,115; unsupported cells
  159,341. Maximum observed 72,156 vertices (capacity131,072). See
  `results/mesh-verify.txt`.
- 17 actual gameplay/renderer frames, 326,400 exact RGBA8+quantized D24
  pixels and 205,188 exact ordered local vertices. Actual camera movement
  across negative/zero seams, deliberate amber placement/removal, partial
  overlap rebase, explicit near ±30M teleport, foreign context rejection and
  restoration, low/zero cache full streaming, small cap rejection pass.
  Initial25 sections rebuilt; stable/walk25 hits and zero upload; edit rebuild
  5, retain20; overlap 15 rebuilt+10 retained; far teleport25 rebuilt.
- Independent reviewer source, made path-portable and rerun: 176 separate
  geometry builds, 5,354,220 exact vertices/892,370 ordered faces including
  both triangle cross products, original RGB bits, foreign owner/palette,
  unknown seam and cap; reverse candidate-first then baseline actual EGL17
  frames/326,400 exact color and quantized depth pixels. See
  `review-independent.rs`, `review-reverse_egl.rs` and
  `results/independent-review.txt`.
- At the far scene rich:25 entries (8,400 B metadata), cached vertex bytes
  1,152,000 B, transient0, scratch backing49,152 B. Low:2 entries (672 B),
  cached92,160 B, transient46,080 B, same scratch; stable low cache streams
  23 every frame. Zero:0 retained cache, transient46,080 B and same scratch.
- In the benchmark initial fixture, rich and flat retained logical GPU
  payload949,968 B; CPU mesh capacity1,247,232 →49,152 B (-96.1%), plus
  rich metadata8,400 B. This is only derived mesh storage, not total world
  storage or whole-process memory. Low cache logical GPU payload111,744 B
  (-88.2% vs rich), at higher CPU/upload cost.

## Bounded performance experiment

Baseline A deliberately uses the **same** optimized section mesher, gameplay
steps and resident owner as B but collects one old-style full transformed
float vertex array and keeps one VBO, rebuilding it on any changed
signature/anchor. B uses the section-local cache. These are two test paths
for one engine, not two engines or a comparison against FCL/Minecraft.
Each case: 12 warmed alternating AB/BA pairs on each of CPU6 and CPU7, with
eight actual EGL frames (four for window shift), fixed gameplay route and
identical final color/depth+owner cells/pose digest. Per-frame `glFinish`
is included in timed thread CPU (`CLOCK_THREAD_CPUTIME_ID`) and elapsed
wall; setup/first warm draw and final pixel readback excluded. Software
rendering and shared VM contention mean the two affinities' absolute times
differ substantially. Median of paired B/A changes:

| Workload | CPU6 thread CPU | CPU7 thread CPU | CPU6 wall | CPU7 wall |
|---|---:|---:|---:|---:|
| Stable rich vs flat | -24.3% | -20.6% | -27.6% | -13.0% |
| Amber edit rich vs flat | -45.2% | -54.4% | -36.4% | -46.5% |
| Seam movement rich vs flat | -15.4% | -28.9% | -13.6% | -13.0% |
| Window shift rich vs flat | -42.0% | -49.4% | -46.6% | -36.6% |
| Stable low vs rich | +55.2% | +22.3% | +26.2% | +25.5% |

Raw 120 balanced pairs and digest/work-count invariants are retained in
`results/bench6.csv`, `results/bench7.csv`; `summarize.py` derives
`results/summary.csv` including absolute median microseconds/frame and
nearest-rank p90 of **batch means**, not individual frame p90/P99. On CPU7
the stable rich batch p90 thread CPU regressed from 3.28ms to 4.29ms, wall
4.76ms to 5.15ms; seam wall batch p90 also rose. No blanket latency guarantee.
The deterministic work reduction is clearer than the time result:
eight edits rebuild200→40 sections/upload7,602,048→1,519,488 B; four window
shifts100→60/upload3,802,464→2,277,216 B. Stable zero rebuild/upload in both
rich and flat. Rich uses 25 draws/frame instead of flat's one, a potential
driver/batching cost on real mobile GPUs which this host cannot measure.
The low-budget fallback preserves complete geometry but 184 rebuilds/8
stable frames and 7,000,704 B uploads; do **not** choose it as a performance
default. Rich cache is a promising experimental streaming architecture;
device sustained frame time, thermal, actual GPU memory, buffer lifetime,
pressure behavior, and rendering correctness on Android drivers remain
release gates. No default production change or power/battery claim.
