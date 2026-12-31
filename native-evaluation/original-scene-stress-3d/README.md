# Original multi-Y scene service sustained host stress

This is an **isolated, authored original-world**, host-only QA/performance observation over the frozen
`original-scene-service-3d` source. No production/JNI/Android change, imported Minecraft materials,
Java mods, assets, live user world, external server, or public display. The scene sizes, quality,
mesh, owner, controller, presenter and caps are unchanged. The fixture intentionally exercises
rapid residency changes; it does not represent a consumer's measured gameplay.

## Reproduce

From the Dot cloud workspace, generate a new exclusive output directory with
`python3 launcher-core/native-evaluation/original-scene-stress-3d/prepare.py "$OUT"`.
The generator checks all six pinned service source hashes and invokes its nested pinned generators.
Compile with Rust 1.97:

```sh
rustc --edition=2024 -O --cfg service_fault "$OUT/stress.rs" \
  -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$OUT/stress"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true \
  "$OUT/stress" > "$OUT/high-first.jsonl" 2> "$OUT/high-first-renderer.log"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true \
  "$OUT/stress" --low-first > "$OUT/low-first.jsonl" 2> "$OUT/low-first-renderer.log"
python3 launcher-core/native-evaluation/original-scene-stress-3d/analyze.py \
  "$OUT/high-first.jsonl" "$OUT/low-first.jsonl" > "$OUT/summary.json"
```

`results/` contains bounded raw JSONL of every successful measured complete draw, both policy orders,
derived JSON, and the three actual Mesa renderer lines per order. Analyzer rejects truncated,
duplicate-key, nonfinite, wrong schedule/counters, inconsistent timing sums, malformed caps and
memory receipts. It is an offline structural checker, not an independent attestor of the actual
runtime. Five source-only analyzer tests include 24 raw-row/summary mutations and partial,
duplicate, oversized and wrong-order/type tests. Initial exploratory run failed correctly because
a same-center adversarial target was a no-change transaction; the fixture was corrected without
altering the pinned service. Only final complete runs are published as results.

## Route and exactness

Each route uses radius1 × height2 (18 committed 16³ sections), original seed 41, fixed
160×120 RGBA8+D24, equal controller and source. Exactly 3600 movement/jump calls at f32
nominal 1/60s, plus explicit look calls. 15/30/60 are **logical** seconds at ticks900/1800/3600,
not elapsed device runtime or callback frequency; the test deliberately runs faster than realtime.
A complete offscreen draw every15 ticks plus extra draws at all explicit shifts gives 69,
145 and 289 complete samples at those checkpoints.

Six 600-tick segments each actually walk and jump up a one-block staircase crossing a vertical
section boundary (no forced position for ascent), then traverse a multi-axis shift, x, y and z
shift and exact reverse each. The initial window and five explicit far teleports exercise positive,
negative, near-horizontal-extreme and low/high layers. Successful shifts preserve exact global
f64 coordinates, angles and velocity. Explicit teleports verify exact requested local spawn and
zero vertical velocity. A fixed trace compares every tick's global/local pose bits, center,
owner epoch and scene revision exactly across two policies; additional drawn shifted poses also
compare. Each complete drawn frame is byte-compared in color and quantized D24 against an
independently flattened global-cell adjacency renderer (every frame, not sampled digest only).
Every new committed window is also checked cell-by-cell against authored generator identity.

Per route and per order: 6 actual stair ascents, 48 shifts, 5 far teleports; 3,981,312 exact target
cells; 5,548,800 exact pixel positions (RGBA and depth separately); 289 frame-pose matches and
3600 logical pose matches across policies. All 78 hostile refusals (including incomplete, blocked,
CRC/stale/invalid/pending actions) preserve old exact cells, stamps, pose and completed front
bytes; 30 pending checks; 53 stale receipt checks. A separate small-cap real owner refuses a
far shift, and genuine pre-render/in-render GL error paths preserve old completed front bytes;
recoverable pre-render fault permits explicit reset, ambiguous retirement is latched and three
repeat reset/close/draw calls fail until explicit actual dedicated EGL context retirement. No
automatic recovery or context recycle claim.

## Named memory and Rust requested allocator scope

Both policy routes have exact same thresholds: owner payload proposal 319,668 bytes, 39 slots,
2 jobs. Actual peak 311,416 reserved bytes plus separately named metadata peak 2,232.
Ready owner is exactly 18×8192=147,456 bytes, 18 slots, no live job or staged bytes,
verified every ready tick; pending checks verify owner reservation limits and the explicit staged/live-job ledger.
Proof scratch peak 393,216 plus fixed inline proof 8,104 bytes; separate attachment logical
RGBA8+D24 double-buffer charge 307,200 bytes; these can coexist with renderer buffers.

| named measure | 1 MiB logical cache cap | 512 KiB logical cache cap |
|---|---:|---:|
| float cache frames / diagnostic frames | 155 / 134 | 0 / 289 |
| cache CPU backing peak | 402,112 B | 0 |
| cache logical old+incoming GPU peak | 917,424 B | 0 |
| diagnostic CPU scratch peak | 196,608 B | 196,608 B |
| diagnostic logical old+incoming GPU peak | 267,264 B | 267,264 B |
| Rust requested retained peak minus fixed harness baseline | 550,800 B | 345,984 B |
| Rust requested peak across measured draw call minus fixed harness baseline | 944,016 B | 739,200 B |

The separate test-only Rust global allocator wrapper delegates to System and tracks requested
live allocation sizes/net successful realloc updates. It includes all Rust-owned heap allocations
with the harness's fixed 418,514-byte baseline (preallocated traces, row buffers, registry etc).
The measured peak across a draw call is not the full route instantaneous peak; System.realloc's
internal transient overlap is not observed. C Mesa/EGL/driver allocations, stack, allocator
metadata, physical GPU memory, fragmentation and RSS are excluded. The 235 consecutive
same-epoch/same-mode draw checks per route have **exactly unchanged** Rust requested live
counts before/after; every complete service close/drop returns to the exact pre-service allocator
baseline with zero named live attachments/renderer backing. This is a bounded requested memory
and leak-screen observation, not a whole-process physical memory claim.

## Observed host work and latency, not displayed FPS

Both orders have exact work counts:
- 1 MiB: 49 actual renderer selections (one initial, 24 cache→diag, 24 diag→cache),
  2,340 hits, 2,862 rebuilds, 145,221,984 uploaded bytes.
- 512 KiB: one initial diagnostic selection, no mode changes, 0 hits, 5,202 rebuilds,
  261,835,488 uploaded bytes.
- 5,202 actual section draws and identical pixel output per route for both.

Measured process CPU (Linux CLOCK_PROCESS_CPUTIME_ID, includes Mesa worker threads) and
monotonic wall around actual movement, explicit turn, successful begin/stage/commit calls and
each successful service draw. Verification reference work, readbacks, full-state assertions,
invalid probes and intentional error tests are outside timed service windows. Timed draw includes
actual GL completion and receipt publication, not presentation. Clock overhead is not subtracted.
Two uncoupled sequential policy routes in each order are not a statistically isolated experiment.
No pacing/sleep, GPU/CPU power, actual Android, thermal, physical FPS, or user-device claim.

| completed 289 draw calls | process CPU sum | wall sum | wall nearest-rank P95 |
|---|---:|---:|---:|
| high-first / 1 MiB | 5.126 s | 5.526 s | 87.65 ms |
| high-first / 512 KiB | 2.365 s | 2.587 s | 14.42 ms |
| low-first / 512 KiB | 1.466 s | 1.847 s | 13.98 ms |
| low-first / 1 MiB | 5.809 s | 7.501 s | 139.77 ms |

The 1 MiB initial/changed-selection group alone accounts for 4.378 s / 4.822 s process CPU,
whereas its 235 same-epoch/same-mode draws account for 0.714 s / 0.947 s. This observes
substantial cold-selection churn on this deliberately alternating synthetic route despite fewer
uploads; it is **not** proof that cache memory inherently causes slower execution. The existing
policy is unchanged; use an isolated stable-window admission candidate to investigate churn,
and keep actual Android measurements separate. The machine was not exclusively reserved.

ARM64 Android API29 complete stress executable cross-link (NDK r27c/Rust1.97) succeeds,
AArch64 ELF with four 16 KiB PT_LOAD alignments and actual libEGL/libGLESv3/libc/libm/libdl
dependencies. SHA256 2d10a260f326f1a34ad245cfbe762054466069ffbd9fbb765c305d3514d31b10.
This is cross-link-only, not physical ARM/Android execution; fault hooks are not for shipping.
