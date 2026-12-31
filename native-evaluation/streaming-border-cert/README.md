# Exact neighbor border certificate mesh cache (isolated source study)

Original streaming SectionRenderer rebuilds an entire section when
any complete neighboring section stamp changes, even if only an
interior block changed. This experiment refines that validity check
without changing geometry, owner/persistence, gameplay/dirty rules,
rendering quality, cache admission limits, policy or production code.
No probabilistic hash, external game assets, second gameplay engine,
raw mutable shared world or production default.

## Exact validity proof and live ownership

A complete center Stamp (unique window/owner identity, key,
generation, revision) and exact original palette/registry fingerprint
must remain unchanged. Center cell IDs/colors/geometry and unsupported
cell stats therefore stay exact. The current mesh emits an approved
center cube face iff adjacent cell is known original air, skips an
approved opaque neighbor, and counts unsupported/missing neighbor as
deferred. An interior edit in a neighbor cannot affect the center's
local geometry; only neighbor's corresponding 16×16 border classes
can affect this test. Adjacent opaque material identity/color is
irrelevant to center occlusion, but changing it still requires rebuild
of that neighbor's own center mesh via its changed complete stamp.

For each of four horizontal neighbors (+X, -X, +Z, -Z), retain
two exact 256-bit masks, known-air and approved opaque; both clear
means unsupported. Missing vs present remains separately bound to
the authoritative Signature.neighbors[face] Option stamp. Even
though missing and unsupported both defer today, do not collapse
their identity. Y± remain absent in this one-layer prototype; new
vertical-neighbor semantics would require a separate supported
implementation and tests. Exact index equivalence: +X reads
neighbor x=0; -X x=15; +Z z=0; -Z z=15, each bit y*16+row-local-u.
No hash collision, numeric raw-ID assumption, unknown→air mapping,
face merging or vertex/color change.

Certificate privately owns its associated previous Signature and
exact masks. Renderer-only refresh_session obtains **current live
mesh::signature** internally from actual immutable Session (no
public arbitrary signature/View callback that could forge a cache
hit). capture_session verifies the exact built signature against
live center and all present/missing neighbor views, bound exact
policy and owner. Private helper methods are not adversarial-input
APIs; test-only owner adapter compiled with cfg(cert_oracle) obtains
actual current checked owner stamps/views. Old signature cannot be
provided/mutated by caller. No retained cell references or copied
world payload.

On equal complete signature, zero border scans. If center or exact
policy differs, evict as before. Otherwise check only changed
neighbor stamps; any missing↔present transition conservatively
invalidates, or recompute that neighbor's full 256-cell exact masks
and compare. Only after **all** changed borders compare equal does
private certificate advance to current complete signature. Any
failed comparison leaves old signature unchanged and caller removes
entry; checked view failure returns error, not stale output.
A later exact same border re-entering after generation change can
reuse only if center remains exact and intermediate availability
was not published; actual missing/arrival draw invalidates.

Same cache traversal, admission cap, GPU buffer upload, transient
fallback, full draw and stats; only previously proven identical
mesh/derived stats reused. Rich cache all sections retain same
logical geometry payload. Low-budget retained valid entries may
survive differently versus original broad invalidation, but
deterministic retain-until-invalid policy and configured caps
unchanged; still stream every uncached section, no reduced quality.
Certificates only captured for actually admitted cached entries,
not transient sections. EGL owner and explicit context-loss
generation rules unchanged.

## Exact resource backing

Each certificate adds **256 B** exact masks to existing 336 B
host cache entry (592 B total); signature stored once, not duplicated.
Metadata capacity reserved as original: 25 entries 8,400→14,800 B
(+6,400 B); max49 entries +12,544 B. Low2 entries +512 B,
zero cache no certificate storage. Same 24 B vertices and actual
same cached GPU payload/scratch highwater in the measured rich routes
(949,968 B cached and 49,152 B scratch for typical fixture; far
1,152,000 B cached). Fixed temporary border compare 64 B per changed
neighbor and transient local certificate capture, no independently
allocated cell data. Counts are explicit Rust backing and logical
GPU payload, not allocator/PSS/physical driver allocation.

New admission computes masks for up to four present neighbors,
1,024 classifications per section; initial full25 cache captured
80 present borders (20,480 cells). Stable exact stamp hit scans
zero borders. Eight controlled interior edits checked32 and captured
32 present borders; eight seam edits checked32/captured64. Four
window shifts captured176 borders, no refined reuse because current
neighbor availability changed. Captures/checks are synchronous under
one immutable owner. No hidden deferred work.

## Verification

- Actual checked Owner edit API, **6,156** controlled edits across
  every one of 1,024 horizontal border lanes and all classes,
  same-class different colors and distinct unsupported IDs (including
  builtin air not mapped to original air), plus interior mutations:
  **2,798** reusable, **3,358** invalidated;
  1,572,864 independently compared border classes. Independent
  ordered exact center mesh+face counts on sampled refreshes:
  **2,738,784** exact vertex bit arrays and stats. Multi-neighbor
  transaction (first matches, second differs) rejects without partial
  stamp advance, then exact restoration refreshes both. Missing/
  arrival/re-entered generations, foreign owner/policy and center
  edits explicit invalidation. Actual checked owner test wrappers
  not linked into renderer/Android.
- Independent reviewer actual owner oracle additional 4,534 reuse,
  2,666 invalidations, 7.37M class checks and 1.21M ordered
  visible-face/stat checks exact; final live Session-only API approved.
- Actual GLES3 llvmpipe **35 frames, 672,000 full RGBA8 and sampled
  quantized D24 pixels** bit-identical to original full-stamp cache and
  independent flattened mesh oracle, alternating draw order. Original
  controller placement/remove, signed seam walking, overlap rebase,
  far teleport, low/zero cache, context foreign/restoration and cap
  guards. For every candidate refresh on rich route use fresh exact
  mesh build against previous ordered geometry/Stats: 62 actual
  refreshes, 95,472 additional exact vertices, plus existing 205,188
  independent local mesh vertices. Same nonempty draws and all
  observable owner/mesh stats. Reviewer independently reran all35.
- Controlled interior real controller edits each original rebuild
  5→1, refresh4. Controlled seam edit 5→2, refresh3. No duplicate
  gameplay controller or raw setter added. Shift retains/breaks
  same original signatures where boundary availability changes.
- ARM64 API29 actual cross-linked bounded renderer/owner/controller
  isolated probe, all 4 PT_LOAD alignment0x4000; SHA256
  faca24d50b65cd4313ce2ce815825c650352df8b35a0ae83131e8576a3481785.
  Not run on ARM or packaged into Android.

## Actual paired host performance (no mobile FPS claim)

Rust 1.97 optimized codegen-units=1, x86_64 shared VM pinned logical
CPU6/CPU7; 12 alternating AB/BA pairs each case, eight actual frames
except cold first draw1 and shift4. Current SectionRenderer baseline
(not flattened strawman), same fixture/controller/gameplay route,
same draw count/geometry/logical GPU bytes, final pixel/depth/owner/
pose digest exact. Warm first draw and context/shader/fixture setup
excluded; cold case measures first geometry draw after renderer
creation, not app cold startup. glFinish included, thread CPU and
wall separately, raw pairs preserved. Median paired B/A:

| Case | Rebuilds A→B | Upload A→B bytes | CPU6 | CPU7 | CPU6 wall | CPU7 wall |
|---|---:|---:|---:|---:|---:|---:|
| First draw | 25→25 | 949,968→949,968 | -5.0% | +1.7% | -3.5% | +1.5% |
| Stable | 0→0 | 0→0 | +5.6% | +9.5% | +9.3% | -1.1% |
| Interior edit | 40→8 | 1,483,776→304,128 | **-7.2%** | **-8.7%** | -7.1% | -8.3% |
| Seam edit | 40→16 | 1,483,776→599,040 | +11.5% | -1.3% | +7.4% | -0.8% |
| Original amber edit route | 40→16 | 1,519,488→611,712 | -13.5% | +12.8% | -8.8% | +7.7% |
| Walk | 0→0 | 0→0 | -0.5% | -6.5% | -8.8% | -7.4% |
| Window shift | 60→60 | 2,277,216→2,277,216 | -10.2% | +7.7% | -2.9% | +2.2% |

Controlled interior deterministic rebuild-80%, uploads -79.5%;
controlled seam rebuild-60%, uploads -59.6%. Absolute interior batch
median thread CPU per frame CPU6 1215.3→1131.4µs; CPU7
1281.4→1251.6µs; 8/12 wins each. Median paired ratios differ from
ratio of separate medians. Stable zero scans still regressed CPU
both affinities, metadata larger; seam/edit/shift mixed, some noisy
tail inversions (shift CPU7 worst +321.7%). No per-frame P99,
whole game performance, GPU timing, power/thermal or physical device
claim. Full168 raw balanced pairs, summary includes worst and wins.

**Decision:** retain exact certificate as an isolated edit-focused
work-reduction candidate, not a general performance default.
Unnecessary rebuild/upload reduction is deterministic and substantial,
but fixed metadata/capture overhead and mixed host end-to-end results
need further work; evaluate a compact hot/cold metadata layout and
real Android sustained route before adopting. No change to frozen
0.17 or original renderer default.

## Reproduce

    export RUSTC=/path/to/verified/rustc
    CPU=6 ./run.sh /tmp/border-cert6
    CPU=7 ./run.sh /tmp/border-cert7
    export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
    ./run-arm.sh /tmp/border-cert-arm
    python3 summarize.py results/host-cpu*.csv

All raw timings and exact logs/source pins under results/. No binaries,
user worlds, private data or protected game resources committed here.
