# Exact bounded streaming-cache key→slot index (isolated)

Original full-stamp streaming SectionRenderer linearly searches
all cached entries for each resident section drawn. At full49
entries this is quadratic in cache size. This experiment indexes
the **unchanged original renderer**, not the rejected combined/
split neighbor-certificate experiment. One original controller,
same 24 B float mesh, exact full-stamp invalidation, draw order,
cache admission, missing/unsupported semantics, GPU resources and
world/dirty rules. No alternative engine, asset, production or
default changes.

## Bounded exact index

49 fixed u8 buckets, zero empty or position+1 in existing Vec
(max49). For signed key (x,z), bucket = x.rem_euclid(7)*7 +
z.rem_euclid(7). In a validated contiguous window with radius
0..3, at most7 consecutive coordinates per axis, two distinct
resident keys cannot have same residues on both axes. No hashing
probability or global map. Negative/far signed section keys exact.

Index binds actual full Frame (center/radius/layer/anchor identity),
window/owner id from live center, and checked radius. Frame shape
validation verifies corner inclusion and immediate outside-edge
exclusion. Renderer still prunes exact stale full Signatures and
out-of-frame entries **before** binding or drawing. Any owner,
radius or Frame transition reconstructs/validates index from
remaining actual entries; build fixed temporary 49 bytes and
publish new binding only after all present keys belong to that
owner/frame and no collisions. Same-frame stable binding does not
rebuild table. Context check remains original exact current EGL
owner (context loss requires new renderer). New valid Session
owner/radius in same context can rebind after old entries evict;
foreign context/policy, invalid bounds, wrong owner, stale or
colliding mapping fail closed.

Hot lookup checks full bound frame/radius/owner and frame contains
key. Fetch single slot, validate exact key and **complete existing
Signature** (center/neighbor stamps and policy), never merely
modular bucket match. An unexpected mismatch errors instead of
wrong reuse/no silent stale fallback. No change to current stamp
generation/revision/owner/policy checks. Empty bucket only means
miss under private cache mutation invariant. Per-key linear search
replaced by bounded constant direct lookup, so full-frame cache
lookup O(n), not O(n²); existing prune/signature and mesh work
unchanged.

On insert, check actual valid key/binding and empty bucket before
synchronous append to already reserved Vec (if invariant fails,
destroy candidate GPU buffer and return frame error). On
swap_remove, verify both old/moved keys and exact old positions
before touching either bucket, then clear old/move last slot
and perform same Vec swap_remove; no intervening fallible operation.
No reference or pointer to stale Vec entry stored. Clear/reset
together on explicit renderer destroy. Index and all mutations
private to same renderer; synthetic unit helpers are not an
untrusted external key/signature service.

96 B fixed inline index (49 u8 slots plus exact Frame,
window/radius/binding padding), renderer object136→232 B. No extra
heap, entry stride still336 B, all retained/peak entry backing,
logical GPU VBO/scratch identical. Rebind temporary 49 B array
and bounded local scalars, not actual stack highwater or PSS.
Cache capacity still <=49 and <=8 MiB logical GPU payload.
Zero/low cache index storage still fixed96 B; no extra entries.

## Verification

- Fixed-index oracle: 1,600 actual signed Frame binds with radius
  changes and near ±30M origins, 9,150 inserts and 9,149 swap removals
  (plus final explicit remove), **128,482** exact lookup/refusal
  checks including 14,348 misses. Random low/full counts, arbitrary
  insertion order, signed movement, stale revision/neighbor/policy/
  owner, duplicate, wrong Frame layer, invalid radius, bounds and
  failed rebind rollback. Every complete mapping independently
  reconstructed and compared from entries. No stale index assumed
  from approximate key equality.
- Actual GLES3 llvmpipe **72 frames, 1,382,400 full RGBA8 and sampled
  quantized D24 pixels** exact versus the original full-stamp
  renderer and independent flattened reference, alternating order.
  Every mesh work count and logical retained/cache backing exactly
  equal. 1,265 complete live index recaptures/test-only full
  reconstruction, plus existing 205,188 ordered local vertices.
  Actual interior/seam edits, signed walks/rebases/teleport,
  low/zero-cap churn and far signed keys, same EGL renderer with
  different live owners/radii0..3/Frame layers, foreign-policy
  failure then exact stable recovery, foreign/restored EGL context
  and small-limit refusal. Test oracle compiled only cfg(index_oracle).
- ARM64 API29 actual controller/owner/renderer cross-link into
  isolated compile probe, 4 PT_LOAD align0x4000, real EGL and GLESv3
  symbols. SHA256
  35f32966edf999f43ba1a04ea29961e13b8909ed9f46efd97fc53009d38dae47.
  No execution on ARM/Android, no new production .so.

## CPU measurements: isolated lookup vs actual EGL

Rust1.97 optimized codegen-units=1. Two independent logical pinned
CPU6/CPU7 on shared x86_64 VM. Two distinct comparisons, same exact
original full-stamp cache, not flattened strawman:

**Metadata-only lookup:** Actual Session signatures and precomputed
current signature queries, same checked 336 B metadata layout
with stats/buffer values, no GL or current signature generation.
Includes index's actual stable Frame binding check per sweep and
full key/stamp/owner/frame comparison on lookup. Original linear
find against direct slot lookup. 18 AB/BA pairs per case/affinity,
full9/25/49 and low2 cache. Exact lookup result and digest.
Per full-window sweep, deterministic complete Signature equality
calls (not instruction counts, index also checks frame/key/owner):
9:45→9, 25:325→25, 49:**1,225→49**; low2 in25:49→2,
low2 in49:97→2. Median paired thread CPU:

| Resident/cache entries | CPU6 A→B µs/sweep | CPU6 paired | CPU7 A→B | CPU7 paired |
|---|---:|---:|---:|---:|
| 9/9 | 0.238→0.273 | -6.6% | 0.254→0.356 | +8.5% |
| 25/25 | 1.127→0.582 | **-54.7%** | 1.145→0.554 | **-48.9%** |
| 49/49 | 3.740→1.148 | **-70.5%** | 4.133→1.198 | **-70.1%** |
| 25/2 | 0.133→0.112 | -23.5% | 0.212→0.149 | -22.7% |
| 49/2 | 0.393→0.230 | -38.1% | 0.647→0.472 | -29.4% |

Full49 36/36 wins, full25 35/36, absolute few microseconds, not
render/frame latency. Full9 mixed and low cache tails regress.
180 raw balanced pairs. Ratio of medians need not equal median
paired ratio.

**Actual EGL:** 12 AB/BA pairs per route/affinity (240 total),
eight real frames except first draw1 and shift4. Same actual
signed-window controller, original 24 B mesh/cache, exact all
work/rebuild/upload/hit/draw/memory and final RGBA/depth/owner/
pose digest; context, warm draw, input setup and readback outside
timing, glFinish included; first draw measures geometry cache
creation not app boot. Median paired changes:

| Route | CPU6 thread CPU | CPU7 thread CPU | CPU6 wall | CPU7 wall |
|---|---:|---:|---:|---:|
| First draw r2 | -6.2% | -13.0% | -5.5% | -14.1% |
| Stable r1 (9) | +13.0% | +0.5% | -1.7% | -11.2% |
| Stable r2 (25) | +3.3% | -18.7% | +9.8% | -12.3% |
| Stable r3 (49) | +2.2% | -9.2% | +4.4% | -4.0% |
| Interior edit r2 | +3.8% | -0.9% | +3.0% | +3.6% |
| Seam edit r2 | -11.1% | -5.4% | +0.8% | -3.5% |
| Shift r2 | +24.5% | +20.7% | +4.7% | +5.4% |
| Shift r3 | -4.2% | +2.9% | -3.6% | +2.6% |
| Low stable r2 | +12.1% | +11.9% | +15.9% | +12.9% |
| Low edit r2 | -9.0% | +18.1% | -5.4% | +10.1% |

Actual stable/shift/low CPU not consistently improved; shared VM and
software rendering dominate the few-microsecond isolated lookup cost.
All raw pairs retained, summary includes absolute medians, paired
ratios, wins/worst. Some very large tail reversals (shift r2 CPU6
worst +593.7%); no guarantee on every sample, no individual frame
P99 or actual device/physical GPU/power/thermal claims.

**Decision:** exact bounded O(n) lookup is a useful isolated
algorithm candidate for larger cache counts; clear isolated lookup
benefit, only96B inline extra. Reject universal performance default
due mixed actual rendering and consistent r2 shift/low stable
regression. Do not combine with unrelated certificate/packed/culling
experiments without new controlled evidence. No change to production.

## Reproduce

    export RUSTC=/path/to/verified/rustc
    CPU=6 ./run.sh /tmp/stream-index6
    CPU=7 ./run.sh /tmp/stream-index7
    export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
    ./run-arm.sh /tmp/stream-index-arm
    python3 summarize.py results/host-cpu*.csv results/lookup-cpu*.csv

Source pins, raw data and complete oracle logs in results/. No
binary, private/user world or protected game assets included.

Independent reviewer final source gate: separate BTreeMap oracle
20,800 binds, 99,516 adds, 99,132 removals, 155,309 overlaps,
436,800 exact lookup/miss and 1,040,100 stale/alias refusals.
Actual exact-source Mesa recompile reran all72 frames, pixel/
depth/ordered vertices and full mapping recaptures. Structural
index coupling, modular injectivity and current live signature
scope independently approved. No production/default adoption.
