# Exact selective 3D proof rows across committed epochs (source-only)

Isolated candidate against canonical .23/.24 separate original read-only
and D224 modules. No production change, APK, default policy, external
deployment, second engine, F256, new save data/schema, or changed graphics
quality. Existing prior code-layout and unretained R/C/X negative
experiments remain rejected; see PREVIOUS-UNRETAINED.md for clearly
scoped observed history.

Presenter::prove already stores a complete fixed18-row exact
(signature, byte count) proof. On a changed owner epoch, original code
rebuilds every section's exact CPU geometry even if only one cell or a
metadata stamp changed, then discards the float scratch. This trial
recomputes every live committed full signature including actual six
neighbors/presence and exact material policy. Only if an immutable
complete previous proof has the same unique owner, strictly earlier
epoch and exact equal current row signature does it reuse that row's
previous proven byte count. Current Frame/epoch/actual first owner
guard, same-frame ordered index+key check, bounded18 lookup on shift.
Misses still run the exact original checked float builder. Old proof
remains untouched until the entire new proof succeeds. Warm same-key
return unchanged. Scratch capacity reservation, named peak telemetry,
renderer admission and actual rendering/upload/cache/GL/fault/receipt
are unchanged: no allocation savings claimed merely from this patch.
All changed edits/metadata ACK/pin and committed window moves increment guarded owner epoch; stages
and cancellation never mutate committed cells. Full signature includes
metadata revision, generation, dirty/pinned and all neighbor presence;
not a hash, pointer, collision or scene revision shortcut.

Exact canonical source generator pins all272 native leaves; only
generated presenter.rs differs, no old actual repo source changed.
Actual correctness and timing below; no automatic enablement. Final extended multi-epoch directed regression and standalone actual
57/57 Rust gate passed. All source-only evidence is complete.

## Evidence: actual exact proofs, geometry and ABI

Exact generator output sole changed presenter.rs for both already
independent canonical source roots:
1b9249a5d7a66d04de183abb5d45cb4a68737749133b9bcfc9b6d67b6f931968.
Restored exact prior 272 native source pins, original renderer, mesh,
storage, controller, C/JNI wrappers byte-identical after scratch prefix
rebase. No prior unretained trial source reconstructed.

Test-only instrumented actual original proof calls with an independently
computed global-cell reference for every section:
- Actual center edit, complete metadata ACK and pin/unpin each reuse
  12/18 rows, rebuild 6 rather than18 (two-thirds fewer proof meshes).
- Actual corner edit/ACK reuse14, build4. Exact earlier proof can serve
  data across epochs only by the freshly computed full live signature.
- Foreign same-shape and same-epoch owner never reuses. Same committed
  epoch/staged/canceled pending windows no new proof work. A real
  radius1 adjacent shift reuses zero rows despite overlapping sections:
  each retained column has a changed missing/present neighbor. Honest
  original full18 build; no spatial-overlap shortcut.
- Late actual tiny vertex-cap failure after14 reused rows and four
  attempted changed builds preserves every prior proof row, key, byte
  total, counters and absent front exactly. No new published partial
  proof. This uses actual private Presenter CPU proof + original owner.
  The proof is a complete successful CPU preflight, not necessarily a
  successfully presented GPU frame; reused counts do not grant display
  or edit authority. All original GL verification still runs.
Detailed final directed output retained: three actual intervening epochs
including raw revert and another edit preserve revision invalidation,
10 exact unaffected rows reused and 8 rebuilt; subsequent two real metadata
ACKs same 10/8, actual no-op pin0/0. Never reuse merely because raw cell
reverted to earlier value. Final extended gate PASS.

Seven distinct actual baseline/candidate oracle cases: 74 operations
per arm, 54 complete fixed-size (160×120) Mesa pbuffer frames per arm
(1,036,800 RGBA8 and quantized-D24 pixel positions). Every actual
proof row compared to separately generated independent global-cell
adjacency reference; every rendered frame compared against independent
flattened original float reference. Actual literal trace cmp of
52,101,088 bytes per arm across proof-only/far, warm and edited
complete draw cases: exact pixels, actual current owner full stamped
cells, local/global pose, revisions, canonical D224 Delta bytes and
actual draw work. Actual legitimate ray edits, no synthetic save ACK
or user data. Exact trace hashes retained; large synthetic trace files
deleted after literal comparison. Existing proof allocation and actual
renderer operations/quality unchanged.

Standalone real candidate JDK -Xcheck:jni actual current RO22 and
D22426 suites restored independently (not old100 combined prior stage,
not a replacement production DSO): RO74158 checks/18 frames345600
pixels/9 copies/326 stairs, independent184, default2709/6 actual
pbuffer swaps; D22437912 checks/24 exact frames460800 pixels/20 swaps
and four real child cuts, independent4034/57600 pixels and exact
signed durable bytes/tiny budget refusal. Host SHA files retained.
Existing actual Rust57 suite passed 57/57 after these host gates,
including real negative-Y seam edit/save/reopen, full16384-entry cap
refusal, partial stamped ACK and exact old/candidate disk reconciliation,
actual abrupt child cuts and 5 exact RGBA8/quantized-D24 frames (96000
pixel positions per format) against independent flat renderer.

Normal isolated A/B ARM64 API29 native DSO with both unchanged class
interfaces, separate existing RO and D224 Rust archives, exact48 scoped
JNI (22+26), same six dependent DSOs, four 16KiB-aligned PT_LOAD,
nonexec stack, no TEXTREL. This is not a canonical old100 APK or build
of its other archives:
- A 802,856 B SHA 70895cc2caa000fe7e801e440e689f620da71acf183f9191addda8e3e712bd58.
- B 807,080 B SHA 1b9c7d587b791b7ca6acad54f51b2e032d09acbf9c2d0bf906f056e034cf98ba.
Additional 4224 native file bytes (~0.53%) for this isolated48 link,
not process memory. Normal ARM cross-link verification only, no actual
device execution.

## Performance and requested memory: source-only candidate, not default

112 balanced matched AB/BA groups (8 pairs per mode ×7 modes ×2
pinned logical CPUs1/8), 8448 actual operation/frame rows across A/B.
Full exact reproducible raw CSVs and independent validation of every
pair/work/digest/summary ratio retained. 2048 actual stamped ray edit
proof-only operations per arm; 1984 actual complete pbuffer draws per arm
across both affinities; additional 192 far proof-only operations per arm.
Proof-only uses same private actual Presenter::prove via test-only wrapper
with actual committed scene_view, excluding actual renderer execution;
complete draw uses unchanged actual Presenter::draw including GL completion.
Thread CPU excludes Mesa workers, process CPU includes them; wall is
actual host offscreen service completion. Timing excludes input,
stage/commit before draw, independent reference and byte output.
Actual test image is fixed size, no hidden quality or work reduction.

No new retained mesh/proof arrays, no heap changes. Every paired
requested allocation/reallocation count, exact proof scratch high
water and logical work/renderer upload byte count equal. Actual
changed proof still one exact 393216-byte request, warm unchanged
zero requests, all paired requested-live rows also equal. These are
named requested Rust System allocator bytes, excluding driver backing,
stack, OS pages, allocator overhead, VRAM and physical memory. This
candidate saves duplicate proof CPU geometry construction, not
allocation or GL upload work.

Both runs overlapped separate functional tests/other cloud work;
frequencies and resource contention produce large absolute variability.
Ratios below are medians of 8 matched per-workload group sums versus
canonical A; grouped P90 uses nearest rank (8-pair max), and actual
per-operation/frame wall P95 is separately calculated from raw samples.
None are physical Android frame times/P99/FPS/power measurements.

| CPU | Route | Actual workload | Thread CPU group median/P90 | Wall group median/P90 | Per-operation wall P95 B/A |
|---:|---|---|---:|---:|---:|
| 1 | ro | proof-far | 1.061 / 2.059 | 1.031 / 1.706 | 1.181 |
| 1 | ro | draw-far-diag | 0.990 / 1.586 | 0.948 / 1.954 | 1.564 |
| 1 | ro | draw-warm-cache | 1.117 / 1.500 | 0.954 / 1.450 | 0.787 |
| 1 | ed | draw-warm-cache | 0.864 / 1.269 | 0.823 / 1.039 | 0.844 |
| 1 | ed | proof-edit | 0.311 / 0.439 | 0.316 / 0.424 | 0.556 |
| 1 | ed | draw-edit-cache | 0.729 / 0.840 | 0.749 / 0.852 | 0.719 |
| 1 | ed | draw-edit-diag | 0.778 / 1.509 | 0.789 / 1.735 | 1.213 |
| 8 | ro | proof-far | 0.872 / 1.707 | 0.901 / 1.937 | 0.693 |
| 8 | ro | draw-far-diag | 0.826 / 2.125 | 0.827 / 2.686 | 0.857 |
| 8 | ro | draw-warm-cache | 0.892 / 2.059 | 0.954 / 1.711 | 0.745 |
| 8 | ed | draw-warm-cache | 1.225 / 1.827 | 1.029 / 1.549 | 0.721 |
| 8 | ed | proof-edit | 0.323 / 0.358 | 0.312 / 0.529 | 0.366 |
| 8 | ed | draw-edit-cache | 0.584 / 1.510 | 0.609 / 1.192 | 0.748 |
| 8 | ed | draw-edit-diag | 0.670 / 0.838 | 0.702 / 0.981 | 0.682 |

Actual changed edit **CPU-only proof** paired median 0.311/0.323
(68.9%/67.7% lower), grouped CPU P90 0.439/0.358, all16 matched
groups faster. Paired wall median0.316/0.312, grouped P90 .424/.529.
This supports the mechanism, not a universal framerate increase.
Complete cached dirty-draw CPU medians .729/.584 (27.1%/41.6%
lower), diagnostic dirty .778/.670 (22.2%/33.0% lower). Actual
complete service wall medians also lower on both affinities. But
cached dirty CPU8 grouped tail 1.510 and diagnostic CPU1 1.509, the
latter actual per-frame wall P95 ratio1.213. Read-only/no-reuse far
and unchanged warm controls mixed, including some regressed medians/
tails despite the same early warm algorithm. Not evidence of universally
faster or no-regression rendering.

**Retain the isolated option as promising targeted CPU optimization;
do not automatically enable in any production APK.** Unlike previous
lost negative R/C/X count-only, selective dirty proof CPU result is
robust across both affinities. Full-display/device performance, warm/no
reuse latency and device thermal behavior require matched real ARM
phone tests before adoption. The present radius1 adjacent shifts
provide no reusable rows; a future independently measured simpler
same-Frame-only changed proof fast path is reasonable if code layout
or cold scans cause regressions. Do not infer a whole-engine default
or combine with previously rejected layout/renderer experiments.

## Reproduce

All scripts accept the exact repository native source root (complete
272 verified pin closure), fresh scratch output, verified Rust1.97 /
NDK r27c / API29 / JDK21 / official JNI headers (isolated host include
copy). No generated binaries, APK, user data or large traces in repo.
- run-directed.sh: actual owner/GL proof tests with separate counters
  inserted only in the generated B test, not normal source.
- build-probes.sh: separate original canonical A/B roots, one test
  proof inspector append, actual read-only + D224 local harness.
- measure.py PROBE_OUT OUT oracle: exact independent proof/pixel
  and literal trace cmp; BENCH_CPUS=5 used.
- measure.py PROBE_OUT OUT bench:
  BENCH_CPUS=1 BENCH_PAIRS=8 for full seven cases, CPU8 repeated
  using BENCH_CASES=ed:proof-edit,ed:draw-edit-cache,ed:draw-edit-diag
  and separate ro:proof-far,ro:draw-far-diag,ro:draw-warm-cache,ed:draw-warm-cache.
- validate.py RESULTS: independent complete raw groups and summary gate.
- build-arm.sh: actual normal isolated48 A/B link gate.
- run-host.sh: standalone actual RO22/D22426 JDK/EGL + Rust57.
No physical phone, Android presentation, F256 addition, old100 APK
or remote repository release performed by this study.

