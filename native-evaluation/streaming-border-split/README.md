# Hot/cold metadata split for exact neighbor certificate cache (isolated)

Current combined exact border-certificate experiment adds 256 B to
each 336 B cached entry (592 B stride). Stable lookup/prune should
need only hot signature, key, stats and GPU buffer metadata. This
source study separates cold mask fields into one bounded parallel
allocation. Original full-stamp renderer A and combined certificate
renderer B unchanged; candidate split C only. No production default,
no data/quality reduction, no new engine, no user/MC data.

Motivation: Chilimbi, Davidson and Larus, [Cache-Conscious Structure
Definition (PLDI 1999)](https://www.microsoft.com/en-us/research/publication/cache-conscious-structure-definition-2/)
describes grouping fields by temporal access affinity in their
measured workloads; [Arm Mali optimization guide](https://developer.arm.com/-/media/Files/pdf/graphics-and-multimedia/Guides/DUI0555C_mali_optimization_guide.pdf)
discusses locality of contiguous structures. These are motivation,
not a guaranteed win for this bounded cache. Our implementation and
measurements are original.

## Exact hot/cold ownership

- One hot Vec of the original 336 B stride entries (complete owner/
  generation/revision/key/neighbor signature, stats, buffer), one
  cold Vec of exact 4×two×256-bit masks (256 B stride). Both reserved
  once for identical bounded max entries before GPU allocation; reject
  capacity mismatch. Private Cache owns both. Paired push, swap_remove
  and clear are the only order mutations; preallocated valid indices
  and no fallible allocation between paired mutations. Cold mask
  shares exact hot index, no duplicate signature, pointer to stale
  view, hash, extra allocation per entry or world copy.
- Current live Session signature obtained from existing mesh::signature
  exactly as baseline. Exact same signature stable fast path reads
  **only hot backing**, no cold index. Center/policy mismatch
  invalidates without cold comparison. Only changed neighbor path
  checks corresponding cold certificate, preserving B's exact
  comparison order, missing/present distinction, air/approved
  opaque/unsupported semantics; current complete hot signature
  updates only after all comparisons match. Actual view callback and
  masks private inside renderer, not untrusted signature input.
- Same cache budget, admission, full stats, rebuild, transient
  streaming, dirty/owner/context semantics and exact draw order as B.
  Cache metadata, GPU payload/scratch and every observable work
  counter except new cold-path counter equal between B/C. Both
  differ from A only by exact neighbor reuse already established.
- Test-only split_oracle derives full live current signatures and
  recaptures masks for **every** retained hot/cold pair after each
  draw, explicitly checks vector lengths/indices and exact proof,
  not part of timed or compiled Android runtime.

## Exact memory backing and validation

A/B renderer object136 B, C160 B (+24 B second Vec descriptor).
A at25 entries hot8,400 B; B combined14,800 B; C exact hot8,400 +
cold6,400 =14,800 B. At max49 A16,464; B/C29,008 (C hot16,464 +
cold12,544). Low cap2 A672; B/C1,184 (C hot672 + cold512).
Zero cache has zero reserved backing, C object still +24 B.
Retained backing equals peak reserved backing for these fixed
allocations (no reallocation after initial reserve, only bounded
local capture/move temporaries). Two allocation blocks rather
than one may differ in allocator/driver/RSS overhead; no physical
process/GPU memory claim. Actual logical VBO and CPU scratch
identical B/C for all timed rich/low routes; no additional mesh.

**51 actual GLES3 frames, 979,200 full RGBA8 and quantized D24
pixels** exact across A/B/C and independent flattened reference,
rotating draw order. **836 full live hot/cold alignment recaptures**
after actual draws/edits/evictions, including low/zero cap, repeated
actual controlled interior/seam edits and seven explicit low-cap
window shifts including far signed coordinates, foreign/reused EGL
and bounds. 78 actual refreshed sections and 120,048 bit-exact
ordered vertices/stats against previous live mesh, plus existing
205,188 independent local vertices. Cold checks zero on stable/walk.
Same GPU logical payload, work/stats, exact certificate decisions
and context behavior B/C every frame. No altered gameplay.
ARM64 API29 actual bounded renderer/controller/owner cross-link
probe final source SHA256
5cf2e56efa12e33f78ea16342d02b679519fe183ed9b0ec2e68d946fbee62623,
4 PT_LOAD align0x4000; not executed on physical device.

## Actual three-arm paired performance

Rust1.97 optimized, same actual EGL bounded cache and route/fixture,
x86_64 shared VM two pinned independent logical affinities CPU6/CPU7.
12 triplets per workload per affinity, all six order permutations
twice, A=base original, B=combined, C=split. Eight real EGL frames
per sample (first draw1/shift4); glFinish included, thread CPU/wall
separate, final full color/depth/owner/pose digest exact. Context/
shader/fixture and warm first frame outside timed loops; first draw
is geometry cache creation only, not app boot. Every B/C work count
exact except cold-check counter; A still same complete draws.
**216 balanced triplets, 648 arm samples**, all raw retained.

Median paired thread CPU percentage, C versus original A and
combined B (negative=faster):

| Route | C vs A CPU6 | C vs A CPU7 | C vs B CPU6 | C vs B CPU7 |
|---|---:|---:|---:|---:|
| First draw | -1.1% | +0.5% | +5.7% | +6.1% |
| Stable | +30.8% | +7.8% | +19.3% | -0.7% |
| Interior edit | **-15.4%** | **-11.2%** | -6.6% | -16.0% |
| Seam edit | -4.6% | -11.3% | -4.5% | -7.7% |
| Original amber edit | -12.7% | -7.1% | -13.3% | -4.5% |
| Walk | -9.3% | +13.6% | -2.2% | +7.5% |
| Shift | +7.3% | +6.8% | +5.2% | -7.3% |
| Low stable | +17.0% | -7.5% | +7.9% | -3.4% |
| Low edit | -3.1% | +6.7% | -3.8% | +3.5% |

Interior deterministic work reduction same B/C: A40→8 rebuilds,
1,483,776→304,128 B uploads; seam A40→16, upload599,040 B.
Low edit A200→192 rebuilds/7,382,016→7,087,104 B uploads,
B/C identical; low budget streaming still expensive. Stable same
zero rebuild/upload all arms; split cold checks zero, yet stable
CPU not improved. Shift same rebuild/upload as A/B; added capture
cost remains. Detailed absolute medians, paired wall, wins,
worst paired tails in results/summary.csv; noisy large tail
inversions (stable C/B CPU6 worst +491%). No individual frame
P99, phone FPS, CPU thermal/power or physical GPU claim. Do not
infer additive gains with other isolated mesh experiments.

## Isolated metadata-size lookup sweep

Supplementary synthetic layout-only CPU test, actual current Session
signatures and actual combined certificates, same checked Rust sizes
336/592/336 B with C cold backing separate. Precomputed live signatures
are reused specifically to isolate metadata stable equality and
linear draw-search scan, not full signature generation, GL or render.
A/C use same hot lookup code. Cold dummy layout backing in this
microbench is not a fake live certificate; actual cache correctness
above tested explicitly. 72 balanced triplets, 216 arm samples:

C/B median paired CPU: radius1 +19.6%/-7.6%; radius2 +1.4%/-6.0%;
radius3 -4.7%/+4.4% (CPU6/7). Radius3 separate median lookup sweep
CPU6 A11.17/B16.13/C10.53µs, CPU7 A14.80/B13.99/C15.49µs.
No consistent layout-only speedup across affinities. Actual renderer
stable regressions confirm no reliable blanket hot/cold split win.

**Decision:** keep isolated exact edit-focused work candidate; reject
general/default adoption. Smaller hot stride alone did not fix
stable path latency. Next investigate bounded exact key→slot
lookup to remove repeated linear signature searches rather than
assuming temporal locality win. No changes to 0.17 production.

## Reproduce

    export RUSTC=/path/to/verified/rustc
    CPU=6 ./run.sh /tmp/border-split6
    CPU=7 ./run.sh /tmp/border-split7
    export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
    ./run-arm.sh /tmp/border-split-arm
    python3 summarize.py results/host-cpu*.csv results/layout-cpu*.csv

Source hashes and exact raw logs/data in results/. No binary, raw
user world, protected game asset or private data committed.
